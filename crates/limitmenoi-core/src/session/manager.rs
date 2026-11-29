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
/// Fail-open: a storage error never stops optimization. Session state stays
/// in memory, a warning is logged once per outage, and storage is tried again
/// on the next operation, so a transient error (a busy or locked database)
/// does not disable persistence for the rest of the process. Items recorded
/// during an outage are not persisted. Deletion is the exception: [`purge`]
/// reports a storage error, because data the user asked to delete may still
/// be on disk.
///
/// Calls block on storage; the runtime makes them off the async executor.
/// Call [`recover`] once, before anything else.
///
/// [`purge`]: SessionManager::purge
/// [`recover`]: SessionManager::recover
pub struct SessionManager {
    store: Option<Box<dyn SessionStore>>,
    /// Whether the last storage operation succeeded.
    healthy: bool,
    /// An expiry purge that storage did not perform. Memory is already
    /// purged, so the next new session retries it in storage.
    purge_pending: bool,
    sessions: HashMap<SessionId, SessionRecord>,
    retention: Duration,
}

impl SessionManager {
    /// A manager that persists to `store` (or keeps state in memory only when
    /// `None`) and keeps sessions for `retention` after their last activity.
    pub fn new(store: Option<Box<dyn SessionStore>>, retention: Duration) -> Self {
        Self {
            store,
            healthy: true,
            purge_pending: false,
            sessions: HashMap::new(),
            retention,
        }
    }

    /// Whether session state is being persisted: a store is configured and
    /// its last operation succeeded.
    pub fn is_persistent(&self) -> bool {
        self.store.is_some() && self.healthy
    }

    /// Service start: purges expired sessions, then loads the rest. Sessions
    /// that were active become dormant until their next item. Returns the
    /// number of sessions recovered.
    pub fn recover(&mut self, now: Timestamp) -> usize {
        self.purge_expired(now);
        let Some(Ok(loaded)) = self.with_store("load sessions", |store| store.load_sessions())
        else {
            return 0;
        };
        let count = loaded.len();
        for mut session in loaded {
            if session.state == SessionState::Active {
                session.state = SessionState::Dormant;
                self.with_store("save session", |store| store.save_session(&session));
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

    /// Finds or creates the session `id`, marks it active at `now` and saves
    /// it. A new session also purges expired ones.
    pub fn resolve(&mut self, id: &SessionId, now: Timestamp) -> &SessionRecord {
        let session = self.touch(id, now).clone();
        self.with_store("save session", |store| store.save_session(&session));
        &self.sessions[id]
    }

    /// Records one item's outcome: resolves its session and saves both in
    /// one storage write.
    pub fn record(&mut self, item: &ItemRecord) {
        let session = self.touch(&item.session_id, item.recorded_at).clone();
        self.with_store("record item", |store| store.record_item(&session, item));
    }

    /// Marks the session `id` ended. Returns `false` for an unknown session.
    pub fn end(&mut self, id: &SessionId, now: Timestamp) -> bool {
        let Some(session) = self.sessions.get_mut(id) else {
            return false;
        };
        session.state = SessionState::Ended;
        session.ended_at = Some(now);
        session.last_active_at = session.last_active_at.max(now);
        let session = session.clone();
        self.with_store("save session", |store| store.save_session(&session));
        true
    }

    /// Deletes sessions whose last activity is more than the retention
    /// period before `now`. Returns the number deleted: the storage count, or
    /// the in-memory count when storage is unavailable (the next purge tries
    /// storage again).
    pub fn purge_expired(&mut self, now: Timestamp) -> usize {
        let cutoff = self.cutoff(now);
        let before = self.sessions.len();
        self.sessions.retain(|_, s| s.last_active_at >= cutoff);
        let removed = before - self.sessions.len();
        let result = self.with_store("purge expired sessions", |store| {
            store.purge_inactive_before(cutoff)
        });
        self.purge_pending = matches!(result, Some(Err(_)));
        match result {
            Some(Ok(count)) => count,
            _ => removed,
        }
    }

    /// Deletes the sessions `filter` selects, from memory and from storage.
    /// Returns the number deleted, or the storage error: the records may then
    /// still be on disk.
    pub fn purge(&mut self, filter: &PurgeFilter) -> Result<usize, StoreError> {
        let before = self.sessions.len();
        match filter {
            PurgeFilter::All => self.sessions.clear(),
            PurgeFilter::Session(id) => {
                self.sessions.remove(id);
            }
        }
        let removed = before - self.sessions.len();
        self.with_store("purge sessions", |store| store.purge(filter))
            .unwrap_or(Ok(removed))
    }

    fn cutoff(&self, now: Timestamp) -> Timestamp {
        now.saturating_sub(self.retention)
    }

    /// Finds or creates `id` in memory and marks it active at `now`. A new
    /// session first purges expired ones, but only when there are any (or a
    /// failed purge is pending), so a burst of new sessions does not delete
    /// from storage each time.
    fn touch(&mut self, id: &SessionId, now: Timestamp) -> &SessionRecord {
        if !self.sessions.contains_key(id) {
            let cutoff = self.cutoff(now);
            if self.purge_pending || self.sessions.values().any(|s| s.last_active_at < cutoff) {
                self.purge_expired(now);
            }
        }
        let session = self
            .sessions
            .entry(id.clone())
            .or_insert_with(|| SessionRecord::new(id.clone(), now));
        session.state = SessionState::Active;
        session.ended_at = None;
        session.last_active_at = session.last_active_at.max(now);
        session
    }

    /// Runs `f` on the store, if there is one, and tracks its health: a
    /// warning when it starts failing, a notice when it works again.
    fn with_store<T>(
        &mut self,
        operation: &'static str,
        f: impl FnOnce(&mut dyn SessionStore) -> Result<T, StoreError>,
    ) -> Option<Result<T, StoreError>> {
        let result = f(self.store.as_deref_mut()?);
        match (&result, self.healthy) {
            (Err(error), true) => {
                self.healthy = false;
                tracing::warn!(
                    operation,
                    error = %error,
                    "session storage failed; keeping session state in memory and retrying"
                );
            }
            (Ok(_), false) => {
                self.healthy = true;
                tracing::info!(operation, "session storage is working again");
            }
            _ => {}
        }
        Some(result)
    }
}
