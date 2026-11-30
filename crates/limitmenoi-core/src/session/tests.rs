use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as DeError, StrDeserializer};

use super::*;
use crate::model::{AppliedOperation, ContentKind, ItemId, SessionId};
use crate::pipeline::{OptimizationResult, Outcome, PassThroughReason};

const DAY: u64 = 24 * 60 * 60 * 1000;

fn at(millis: u64) -> Timestamp {
    Timestamp::from_millis(millis)
}

fn sid(id: &str) -> SessionId {
    SessionId::new(id)
}

/// In-memory store whose state the test can inspect, and which can be told
/// to fail.
#[derive(Default)]
struct State {
    sessions: Vec<SessionRecord>,
    items: Vec<ItemRecord>,
    fail: bool,
    calls: usize,
}

#[derive(Clone, Default)]
struct FakeStore(Arc<Mutex<State>>);

impl FakeStore {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }

    fn boxed(&self) -> Option<Box<dyn SessionStore>> {
        Some(Box::new(self.clone()))
    }

    fn check(&self) -> Result<std::sync::MutexGuard<'_, State>, StoreError> {
        let mut state = self.state();
        state.calls += 1;
        if state.fail {
            Err(StoreError::new("injected storage failure"))
        } else {
            Ok(state)
        }
    }
}

impl SessionStore for FakeStore {
    fn load_sessions(&mut self) -> Result<Vec<SessionRecord>, StoreError> {
        Ok(self.check()?.sessions.clone())
    }

    fn save_session(&mut self, session: &SessionRecord) -> Result<(), StoreError> {
        let mut state = self.check()?;
        state.sessions.retain(|s| s.id != session.id);
        state.sessions.push(session.clone());
        Ok(())
    }

    fn record_item(
        &mut self,
        session: &SessionRecord,
        item: &ItemRecord,
    ) -> Result<(), StoreError> {
        let mut state = self.check()?;
        state.sessions.retain(|s| s.id != session.id);
        state.sessions.push(session.clone());
        state.items.push(item.clone());
        Ok(())
    }

    fn load_items(&mut self, session: &SessionId) -> Result<Vec<ItemRecord>, StoreError> {
        let state = self.check()?;
        Ok(state
            .items
            .iter()
            .filter(|i| &i.session_id == session)
            .cloned()
            .collect())
    }

    fn purge_inactive_before(&mut self, cutoff: Timestamp) -> Result<usize, StoreError> {
        let mut state = self.check()?;
        let expired: Vec<SessionId> = state
            .sessions
            .iter()
            .filter(|s| s.last_active_at < cutoff)
            .map(|s| s.id.clone())
            .collect();
        state.sessions.retain(|s| !expired.contains(&s.id));
        state.items.retain(|i| !expired.contains(&i.session_id));
        Ok(expired.len())
    }

    fn purge(&mut self, filter: &PurgeFilter) -> Result<usize, StoreError> {
        let mut state = self.check()?;
        let before = state.sessions.len();
        match filter {
            PurgeFilter::All => {
                state.sessions.clear();
                state.items.clear();
            }
            PurgeFilter::Session(id) => {
                state.sessions.retain(|s| &s.id != id);
                state.items.retain(|i| &i.session_id != id);
            }
        }
        Ok(before - state.sessions.len())
    }
}

fn manager(store: &FakeStore) -> SessionManager {
    SessionManager::new(store.boxed(), Duration::from_millis(7 * DAY))
}

fn item(session: &str, id: &str, now: Timestamp) -> ItemRecord {
    ItemRecord {
        session_id: sid(session),
        item_id: ItemId::new(id),
        kind: ContentKind::BuildLog,
        recorded_at: now,
        outcome: ItemOutcome::Optimized,
        original_bytes: 10,
        optimized_bytes: 4,
        operations: Vec::new(),
    }
}

#[test]
fn a_new_session_is_active_and_named_after_its_adapter() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);

    let record = sessions.resolve(&sid("claude_code:abc"), at(1_000)).clone();

    assert_eq!(record.agent, "claude_code");
    assert_eq!(record.state, SessionState::Active);
    assert_eq!(record.started_at, at(1_000));
    assert_eq!(record.last_active_at, at(1_000));
    assert_eq!(store.state().sessions, [record]);
}

#[test]
fn an_identifier_without_an_adapter_prefix_has_an_unknown_agent() {
    let mut sessions = SessionManager::new(None, Duration::from_millis(DAY));

    assert_eq!(sessions.resolve(&sid("abc"), at(0)).agent, "unknown");
    assert_eq!(sessions.resolve(&sid(":abc"), at(0)).agent, "unknown");
}

#[test]
fn resolving_a_known_session_updates_its_activity_only() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.resolve(&sid("a:1"), at(1_000));

    let record = sessions.resolve(&sid("a:1"), at(5_000)).clone();

    assert_eq!(record.started_at, at(1_000));
    assert_eq!(record.last_active_at, at(5_000));
    assert_eq!(sessions.sessions().count(), 1);
    assert_eq!(store.state().sessions, [record]);
}

#[test]
fn recording_an_item_creates_its_session_and_stores_the_item() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    let record = item("a:1", "item-1", at(2_000));

    sessions.record(&record);

    let session = sessions.session(&sid("a:1")).unwrap().clone();
    assert_eq!(session.last_active_at, at(2_000));
    let state = store.state();
    assert_eq!(state.items, [record]);
    assert_eq!(state.sessions, [session]);
    // The session and the item are written together, in one store call.
    assert_eq!(state.calls, 1);
}

#[test]
fn recovery_loads_active_sessions_as_dormant_and_the_next_item_resumes_them() {
    let store = FakeStore::default();
    manager(&store).resolve(&sid("a:1"), at(1_000));

    let mut restarted = manager(&store);
    assert_eq!(restarted.recover(at(2_000)), 1);
    assert_eq!(
        restarted.session(&sid("a:1")).unwrap().state,
        SessionState::Dormant
    );
    assert_eq!(store.state().sessions[0].state, SessionState::Dormant);

    let resumed = restarted.resolve(&sid("a:1"), at(3_000)).clone();
    assert_eq!(resumed.state, SessionState::Active);
    assert_eq!(resumed.started_at, at(1_000));
}

#[test]
fn ending_a_session_records_when() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.resolve(&sid("a:1"), at(1_000));

    assert!(sessions.end(&sid("a:1"), at(4_000)));
    assert!(!sessions.end(&sid("a:unknown"), at(4_000)));

    let ended = sessions.session(&sid("a:1")).unwrap();
    assert_eq!(ended.state, SessionState::Ended);
    assert_eq!(ended.ended_at, Some(at(4_000)));
    assert_eq!(ended.last_active_at, at(4_000));
    assert_eq!(store.state().sessions[0], *ended);
}

#[test]
fn an_ended_session_that_receives_an_item_is_active_again() {
    let mut sessions = SessionManager::new(None, Duration::from_millis(DAY));
    sessions.resolve(&sid("a:1"), at(1_000));
    sessions.end(&sid("a:1"), at(2_000));

    let record = sessions.resolve(&sid("a:1"), at(3_000));

    assert_eq!(record.state, SessionState::Active);
    assert_eq!(record.ended_at, None);
}

#[test]
fn purge_removes_sessions_inactive_for_longer_than_the_retention() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.record(&item("a:old", "i1", at(0)));
    sessions.resolve(&sid("a:edge"), at(DAY));
    sessions.resolve(&sid("a:new"), at(5 * DAY));

    // At day 8, the cutoff is day 1: inactive since day 0 is expired, since
    // exactly day 1 is not.
    assert_eq!(sessions.purge_expired(at(8 * DAY)), 1);

    assert!(sessions.session(&sid("a:old")).is_none());
    assert!(sessions.session(&sid("a:edge")).is_some());
    let state = store.state();
    assert_eq!(state.sessions.len(), 2);
    assert!(state.items.is_empty(), "items of purged sessions remain");
}

#[test]
fn recovery_purges_expired_sessions_before_loading() {
    let store = FakeStore::default();
    {
        let mut sessions = manager(&store);
        sessions.resolve(&sid("a:old"), at(0));
        sessions.resolve(&sid("a:new"), at(9 * DAY));
    }

    let mut restarted = manager(&store);

    assert_eq!(restarted.recover(at(10 * DAY)), 1);
    assert!(restarted.session(&sid("a:old")).is_none());
    assert_eq!(store.state().sessions.len(), 1);
}

#[test]
fn starting_a_new_session_also_purges_expired_ones() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.resolve(&sid("a:old"), at(0));

    sessions.resolve(&sid("a:new"), at(8 * DAY));

    assert!(sessions.session(&sid("a:old")).is_none());
    assert_eq!(store.state().sessions.len(), 1);
}

#[test]
fn purge_on_request_removes_one_session_or_all() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.record(&item("a:1", "i1", at(0)));
    sessions.record(&item("a:2", "i2", at(0)));
    sessions.record(&item("a:3", "i3", at(0)));

    assert_eq!(sessions.purge(&PurgeFilter::Session(sid("a:1"))), Ok(1));
    assert!(sessions.session(&sid("a:1")).is_none());
    assert_eq!(store.state().items.len(), 2);

    assert_eq!(sessions.purge(&PurgeFilter::All), Ok(2));
    assert_eq!(sessions.sessions().count(), 0);
    assert!(store.state().sessions.is_empty());
    assert!(store.state().items.is_empty());
}

#[test]
fn a_storage_failure_keeps_state_in_memory_and_storage_is_used_again_once_it_works() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.resolve(&sid("a:1"), at(1_000));
    assert!(sessions.is_persistent());

    store.state().fail = true;
    sessions.record(&item("a:1", "i1", at(2_000)));
    sessions.record(&item("a:2", "i2", at(3_000)));
    assert!(!sessions.is_persistent());
    assert_eq!(
        sessions.session(&sid("a:1")).unwrap().last_active_at,
        at(2_000)
    );
    assert_eq!(sessions.sessions().count(), 2);
    assert!(store.state().items.is_empty());

    // A transient failure does not disable storage for the process.
    store.state().fail = false;
    let next = item("a:2", "i3", at(4_000));
    sessions.record(&next);
    assert!(sessions.is_persistent());
    let state = store.state();
    assert_eq!(state.items, [next]);
    assert!(state.sessions.iter().any(|s| s.id == sid("a:2")));
}

#[test]
fn a_purge_that_storage_cannot_perform_is_reported() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.resolve(&sid("a:1"), at(0));
    store.state().fail = true;

    assert!(sessions.purge(&PurgeFilter::Session(sid("a:1"))).is_err());
    assert!(sessions.purge(&PurgeFilter::All).is_err());
    // Memory is purged regardless, so nothing re-saves the session.
    assert_eq!(sessions.sessions().count(), 0);
    assert_eq!(store.state().sessions.len(), 1);
}

#[test]
fn purge_counts_sessions_known_only_to_storage() {
    let store = FakeStore::default();
    manager(&store).resolve(&sid("a:1"), at(0));

    // Not recovered, so the session is in storage but not in memory.
    let mut sessions = manager(&store);

    assert_eq!(sessions.purge(&PurgeFilter::Session(sid("a:1"))), Ok(1));
    assert!(store.state().sessions.is_empty());
}

#[test]
fn a_memory_only_manager_purges_without_storage() {
    let mut sessions = SessionManager::new(None, Duration::from_millis(DAY));
    sessions.resolve(&sid("a:1"), at(0));

    assert!(!sessions.is_persistent());
    assert_eq!(sessions.purge(&PurgeFilter::All), Ok(1));
}

#[test]
fn recovery_from_unavailable_storage_starts_empty_in_memory() {
    let store = FakeStore::default();
    store.state().fail = true;
    let mut sessions = manager(&store);

    assert_eq!(sessions.recover(at(0)), 0);
    assert!(!sessions.is_persistent());
    sessions.resolve(&sid("a:1"), at(1));
    assert_eq!(sessions.sessions().count(), 1);
}

#[test]
fn an_item_record_holds_sizes_and_operation_names_but_no_content() {
    let result = OptimizationResult {
        original: "API_KEY=sk-test-not-a-real-key\nline".to_string(),
        optimized: "line".to_string(),
        applied: vec![AppliedOperation {
            stage: "filter",
            operation: "drop_lines".to_string(),
        }],
        outcome: Outcome::Optimized,
    };

    let record = ItemRecord::new(
        sid("a:1"),
        ItemId::new("i1"),
        ContentKind::TerminalOutput,
        &result,
        at(7),
    );

    assert_eq!(record.original_bytes, 35);
    assert_eq!(record.optimized_bytes, 4);
    assert_eq!(record.outcome, ItemOutcome::Optimized);
    assert_eq!(
        record.operations,
        [RecordedOperation {
            stage: "filter".to_string(),
            operation: "drop_lines".to_string(),
        }]
    );
    assert!(!format!("{record:?}").contains("sk-test"));
}

#[test]
fn every_pass_through_reason_maps_to_an_outcome() {
    let cases = [
        (
            PassThroughReason::StageError { stage: Some("x") },
            ItemOutcome::StageError,
        ),
        (PassThroughReason::Timeout, ItemOutcome::Timeout),
        (PassThroughReason::InputTooLarge, ItemOutcome::InputTooLarge),
        (PassThroughReason::ShuttingDown, ItemOutcome::ShuttingDown),
        (
            PassThroughReason::Excluded(crate::policy::Exclusion::Path),
            ItemOutcome::Excluded,
        ),
    ];
    for (reason, expected) in cases {
        assert_eq!(ItemOutcome::from(&Outcome::PassedThrough(reason)), expected);
    }
}

#[test]
fn storage_codes_round_trip() {
    for &outcome in ItemOutcome::ALL {
        assert_eq!(ItemOutcome::parse(outcome.as_str()), Some(outcome));
    }
    for &state in SessionState::ALL {
        assert_eq!(SessionState::parse(state.as_str()), Some(state));
    }
    assert_eq!(SessionState::ALL.len(), 3);
    assert_eq!(ItemOutcome::ALL.len(), 6);
    assert_eq!(ContentKind::ALL.len(), 6);
    assert_eq!(ItemOutcome::parse("bogus"), None);
    assert_eq!(SessionState::parse("bogus"), None);
    assert_eq!(ContentKind::parse("bogus"), None);
}

#[test]
fn content_kind_codes_match_the_configuration_spelling() {
    for &kind in ContentKind::ALL {
        let de: StrDeserializer<'_, DeError> = kind.as_str().into_deserializer();
        assert_eq!(ContentKind::deserialize(de), Ok(kind));
        assert_eq!(ContentKind::parse(kind.as_str()), Some(kind));
    }
}

#[test]
fn timestamps_clamp_at_the_epoch() {
    assert_eq!(at(5).saturating_sub(Duration::from_millis(10)), at(0));
    assert_eq!(at(5).saturating_sub(Duration::MAX), at(0));
    assert!(Timestamp::now() > at(0));
}

#[test]
fn an_expiry_purge_that_storage_refused_is_retried_by_the_next_new_session() {
    let store = FakeStore::default();
    let mut sessions = manager(&store);
    sessions.resolve(&sid("a:old"), at(0));
    store.state().fail = true;
    sessions.purge_expired(at(8 * DAY));
    assert_eq!(store.state().sessions.len(), 1, "storage refused the purge");

    store.state().fail = false;
    sessions.resolve(&sid("a:new"), at(8 * DAY));

    let ids: Vec<_> = store
        .state()
        .sessions
        .iter()
        .map(|s| s.id.clone())
        .collect();
    assert_eq!(ids, [sid("a:new")]);
}
