//! Session state: LimitMeNoi's own record of the optimization work done
//! alongside one agent session (`docs/architecture/subsystems/session-manager.md`).
//!
//! A session record is metadata only: identifiers, timestamps, sizes and the
//! names of applied operations. It never holds content bodies and never
//! touches the agent's conversation history. Persistence is behind the
//! [`SessionStore`] trait, implemented with SQLite in `limitmenoi-storage`.

mod manager;
#[cfg(test)]
mod tests;

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::model::{ContentKind, ItemId, SessionId};
use crate::pipeline::{OptimizationResult, Outcome, PassThroughReason};

pub use manager::SessionManager;

/// A point in time, in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(u64);

impl Timestamp {
    /// A timestamp `millis` milliseconds after the Unix epoch.
    pub const fn from_millis(millis: u64) -> Self {
        Self(millis)
    }

    /// Milliseconds since the Unix epoch.
    pub const fn as_millis(self) -> u64 {
        self.0
    }

    /// The current system time. A clock set before 1970 reads as the epoch.
    pub fn now() -> Self {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        Self(millis)
    }

    /// This timestamp minus `duration`, clamped at the epoch.
    pub fn saturating_sub(self, duration: Duration) -> Self {
        let millis = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
        Self(self.0.saturating_sub(millis))
    }
}

/// Lifecycle state of a session (see the state diagram in `session-manager.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionState {
    /// Items are arriving.
    Active,
    /// Recovered after a service restart; resumes on the next item.
    Dormant,
    /// The adapter reported the end of the agent session.
    Ended,
}

impl SessionState {
    /// The code used in storage.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Dormant => "dormant",
            Self::Ended => "ended",
        }
    }

    /// The state for a code from [`SessionState::as_str`].
    pub fn parse(code: &str) -> Option<Self> {
        [Self::Active, Self::Dormant, Self::Ended]
            .into_iter()
            .find(|state| state.as_str() == code)
    }
}

/// LimitMeNoi's record of one agent session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    /// Session identifier, `<adapter>:<agent-session-id>`.
    pub id: SessionId,
    /// The adapter that owns the session (the identifier's prefix).
    pub agent: String,
    /// Lifecycle state.
    pub state: SessionState,
    /// When the session was first seen.
    pub started_at: Timestamp,
    /// When the session last received an item or event. Retention is
    /// measured from here.
    pub last_active_at: Timestamp,
    /// When the session ended, if it has.
    pub ended_at: Option<Timestamp>,
}

impl SessionRecord {
    /// A new active session first seen at `now`. The agent is the part of
    /// the identifier before the first `:`, or `"unknown"` when there is none.
    pub fn new(id: SessionId, now: Timestamp) -> Self {
        let agent = id
            .as_str()
            .split_once(':')
            .map(|(agent, _)| agent)
            .filter(|agent| !agent.is_empty())
            .unwrap_or("unknown")
            .to_string();
        Self {
            id,
            agent,
            state: SessionState::Active,
            started_at: now,
            last_active_at: now,
            ended_at: None,
        }
    }
}

/// How one item ended. Mirrors [`Outcome`] without borrowed data, so it can be
/// stored and loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemOutcome {
    /// All stages ran.
    Optimized,
    /// Passed through after a stage error or panic.
    StageError,
    /// Passed through after `service.optimization_timeout`.
    Timeout,
    /// Passed through because it exceeded `security.max_input_bytes`.
    InputTooLarge,
    /// Passed through because the service was shutting down.
    ShuttingDown,
}

impl ItemOutcome {
    const ALL: [Self; 5] = [
        Self::Optimized,
        Self::StageError,
        Self::Timeout,
        Self::InputTooLarge,
        Self::ShuttingDown,
    ];

    /// The code used in storage.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Optimized => "optimized",
            Self::StageError => "stage_error",
            Self::Timeout => "timeout",
            Self::InputTooLarge => "input_too_large",
            Self::ShuttingDown => "shutting_down",
        }
    }

    /// The outcome for a code from [`ItemOutcome::as_str`].
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|outcome| outcome.as_str() == code)
    }
}

impl From<&Outcome> for ItemOutcome {
    fn from(outcome: &Outcome) -> Self {
        match outcome {
            Outcome::Optimized => Self::Optimized,
            Outcome::PassedThrough(PassThroughReason::StageError { .. }) => Self::StageError,
            Outcome::PassedThrough(PassThroughReason::Timeout) => Self::Timeout,
            Outcome::PassedThrough(PassThroughReason::InputTooLarge) => Self::InputTooLarge,
            Outcome::PassedThrough(PassThroughReason::ShuttingDown) => Self::ShuttingDown,
        }
    }
}

/// One operation a stage applied, by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedOperation {
    /// Stage name.
    pub stage: String,
    /// Operation name.
    pub operation: String,
}

/// The optimization record for one item. Sizes and names only, never the
/// content itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRecord {
    /// Session the item belongs to.
    pub session_id: SessionId,
    /// Item identifier.
    pub item_id: ItemId,
    /// What kind of content it was.
    pub kind: ContentKind,
    /// When the outcome was recorded.
    pub recorded_at: Timestamp,
    /// How it ended.
    pub outcome: ItemOutcome,
    /// Size of the content received, in bytes.
    pub original_bytes: u64,
    /// Size of the content returned to the agent, in bytes.
    pub optimized_bytes: u64,
    /// Operations applied, in stage order.
    pub operations: Vec<RecordedOperation>,
}

impl ItemRecord {
    /// The record of `result` for the item `item_id` of `session_id`.
    pub fn new(
        session_id: SessionId,
        item_id: ItemId,
        kind: ContentKind,
        result: &OptimizationResult,
        recorded_at: Timestamp,
    ) -> Self {
        let bytes = |s: &str| u64::try_from(s.len()).unwrap_or(u64::MAX);
        Self {
            session_id,
            item_id,
            kind,
            recorded_at,
            outcome: ItemOutcome::from(&result.outcome),
            original_bytes: bytes(&result.original),
            optimized_bytes: bytes(&result.optimized),
            operations: result
                .applied
                .iter()
                .map(|op| RecordedOperation {
                    stage: op.stage.to_string(),
                    operation: op.operation.clone(),
                })
                .collect(),
        }
    }
}

/// Which sessions to purge on request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PurgeFilter {
    /// Every session and its items.
    All,
    /// One session and its items.
    Session(SessionId),
}

/// A storage failure, as a message. Storage-library types never cross this
/// boundary (OQ-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(String);

impl StoreError {
    /// An error with `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

/// Persistence for session records. Synchronous: the runtime calls it off
/// the async executor (OQ-02).
pub trait SessionStore: Send {
    /// Every stored session that can be decoded. Records that cannot be
    /// decoded are skipped (quarantined), not returned.
    fn load_sessions(&mut self) -> Result<Vec<SessionRecord>, StoreError>;

    /// Inserts or replaces a session record.
    fn save_session(&mut self, session: &SessionRecord) -> Result<(), StoreError>;

    /// Appends an item record. Its session must already be saved.
    fn append_item(&mut self, item: &ItemRecord) -> Result<(), StoreError>;

    /// The item records of a session, in the order they were appended.
    fn load_items(&mut self, session: &SessionId) -> Result<Vec<ItemRecord>, StoreError>;

    /// Deletes sessions last active before `cutoff`, with their items.
    /// Returns the number of sessions deleted.
    fn purge_inactive_before(&mut self, cutoff: Timestamp) -> Result<usize, StoreError>;

    /// Deletes the sessions `filter` selects, with their items. Returns the
    /// number of sessions deleted.
    fn purge(&mut self, filter: &PurgeFilter) -> Result<usize, StoreError>;
}
