//! The Session Manager (pipeline stage 2, Session Resolve).

use std::collections::HashMap;
use std::time::Duration;

use super::{
    ItemRecord, PurgeFilter, SessionRecord, SessionState, SessionStore, StoreError, Timestamp,
};
use crate::model::SessionId;

/// Finds or creates session records, appends item records and enforces
/// retention.
///
/// Fail-open: the first storage error is logged as a warning and storage is
/// no longer used; session state is then kept in memory for the rest of the
/// process (session-manager.md, Failure Modes). Optimization never waits on
/// or fails because of storage.
pub struct SessionManager {
    store: Option<Box<dyn SessionStore>>,
    sessions: HashMap<SessionId, SessionRecord>,
    retention: Duration,
}

impl SessionManager {
    /// A manager that persists to `store` (or keeps state in memory only when
    /// `None`) and keeps sessions for `retention` after their last activity.
    pub fn new(store: Option<Box<dyn SessionStore>>, retention: Duration) -> Self {
        Self {
            store,
            sessions: HashMap::new(),
            retention,
        }
    }

    /// Whether session state is still being persisted.
    pub fn is_persistent(&self) -> bool {
        self.store.is_some()
    }

    /// Service start: purges expired sessions, then loads the rest. Sessions
    /// that were active become dormant until their next item. Returns the
    /// number of sessions recovered.
    pub fn recover(&mut self, now: Timestamp) -> usize {
        self.purge_expired(now);
        let Some(loaded) = self.with_store("load sessions", |store| store.load_sessions()) else {
            return 0;
        };
        let count = loaded.len();
        for mut session in loaded {
            if session.state == SessionState::Active {
                session.state = SessionState::Dormant;
                self.save(&session);
            }
            self.sessions.insert(session.id.clone(), session);
        }
        count
    }

    /// The session `id`, if known.
    pub fn session(&self, id: &SessionId) -> Option<&SessionRecord> {
        self.sessions.get(id)
    }

    /// Every known session, in no particular order.
    pub fn sessions(&self) -> impl Iterator<Item = &SessionRecord> {
        self.sessions.values()
    }

    /// Finds or creates the session `id` and marks it active at `now`. A
    /// new session also triggers a retention purge.
    pub fn resolve(&mut self, id: &SessionId, now: Timestamp) -> &SessionRecord {
        if !self.sessions.contains_key(id) {
            self.purge_expired(now);
        }
        let session = self
            .sessions
            .entry(id.clone())
            .or_insert_with(|| SessionRecord::new(id.clone(), now));
        session.state = SessionState::Active;
        session.ended_at = None;
        session.last_active_at = session.last_active_at.max(now);
        let snapshot = session.clone();
        self.save(&snapshot);
        &self.sessions[id]
    }

    /// Records one item's outcome, resolving its session first.
    pub fn record(&mut self, item: &ItemRecord) {
        self.resolve(&item.session_id, item.recorded_at);
        self.with_store("append item", |store| store.append_item(item));
    }

    /// Marks the session `id` ended. Returns `false` for an unknown session.
    pub fn end(&mut self, id: &SessionId, now: Timestamp) -> bool {
        let Some(session) = self.sessions.get_mut(id) else {
            return false;
        };
        session.state = SessionState::Ended;
        session.ended_at = Some(now);
        session.last_active_at = session.last_active_at.max(now);
        let snapshot = session.clone();
        self.save(&snapshot);
        true
    }

    /// Deletes sessions whose last activity is more than the retention
    /// period before `now`. Returns the number deleted.
    pub fn purge_expired(&mut self, now: Timestamp) -> usize {
        let cutoff = now.saturating_sub(self.retention);
        let before = self.sessions.len();
        self.sessions.retain(|_, s| s.last_active_at >= cutoff);
        let removed = before - self.sessions.len();
        self.with_store("purge expired sessions", |store| {
            store.purge_inactive_before(cutoff)
        })
        .unwrap_or(removed)
    }

    /// Deletes the sessions `filter` selects. Returns the number deleted.
    pub fn purge(&mut self, filter: &PurgeFilter) -> usize {
        let before = self.sessions.len();
        match filter {
            PurgeFilter::All => self.sessions.clear(),
            PurgeFilter::Session(id) => {
                self.sessions.remove(id);
            }
        }
        let removed = before - self.sessions.len();
        self.with_store("purge sessions", |store| store.purge(filter))
            .unwrap_or(removed)
    }

    fn with_store<T>(
        &mut self,
        operation: &'static str,
        f: impl FnOnce(&mut dyn SessionStore) -> Result<T, StoreError>,
    ) -> Option<T> {
        let store = self.store.as_deref_mut()?;
        match f(store) {
            Ok(value) => Some(value),
            Err(error) => {
                tracing::warn!(
                    operation,
                    error = %error,
                    "session storage failed; keeping session state in memory for this process"
                );
                self.store = None;
                None
            }
        }
    }

    fn save(&mut self, session: &SessionRecord) {
        self.with_store("save session", |store| store.save_session(session));
    }
}
