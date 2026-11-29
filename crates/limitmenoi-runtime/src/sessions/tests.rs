use std::path::PathBuf;
use std::time::Duration;

use limitmenoi_core::config::Config;
use limitmenoi_core::session::{
    ItemOutcome, ItemRecord, SessionRecord, SessionState, SessionStore, Timestamp,
};
use limitmenoi_core::{ContentKind, ItemId, SessionId};
use limitmenoi_storage::database::{DATABASE_FILE, Database};

use super::*;

const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

fn scratch_db(test: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("limitmenoi-runtime-tests")
        .join(format!("{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join(DATABASE_FILE)
}

fn item(session: &str, id: &str, at: Timestamp) -> ItemRecord {
    ItemRecord {
        session_id: SessionId::new(session),
        item_id: ItemId::new(id),
        kind: ContentKind::BuildLog,
        recorded_at: at,
        outcome: ItemOutcome::Optimized,
        original_bytes: 3,
        optimized_bytes: 3,
        operations: Vec::new(),
    }
}

#[test]
fn records_reach_the_database_by_the_time_the_recorder_is_dropped() {
    let path = scratch_db("records");
    let now = Timestamp::now();
    {
        let recorder = SessionRecorder::start(Some(path.clone()), WEEK);
        let sink = recorder.sink();
        sink.record(item("a:1", "i1", now));
        sink.record(item("a:1", "i2", now));
    }

    let mut db = Database::open(&path).unwrap();
    let sessions = db.load_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].state, SessionState::Active);
    assert_eq!(db.load_items(&SessionId::new("a:1")).unwrap().len(), 2);
}

#[test]
fn start_recovers_sessions_and_purges_expired_ones() {
    let path = scratch_db("recover");
    let now = Timestamp::now();
    {
        let mut db = Database::open(&path).unwrap();
        let old = SessionRecord::new(SessionId::new("a:old"), Timestamp::from_millis(0));
        let live = SessionRecord::new(SessionId::new("a:live"), now);
        db.save_session(&old).unwrap();
        db.save_session(&live).unwrap();
    }

    drop(SessionRecorder::start(Some(path.clone()), WEEK));

    let sessions = Database::open(&path).unwrap().load_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, SessionId::new("a:live"));
    assert_eq!(sessions[0].state, SessionState::Dormant);
}

#[test]
fn without_a_database_records_are_accepted_and_kept_in_memory() {
    let recorder = SessionRecorder::start(None, WEEK);

    recorder.sink().record(item("a:1", "i1", Timestamp::now()));
}

#[test]
fn an_unusable_database_path_does_not_stop_recording() {
    // A directory where the database file should be.
    let path = scratch_db("unusable");
    std::fs::create_dir_all(&path).unwrap();

    let recorder = SessionRecorder::start(Some(path), WEEK);

    recorder.sink().record(item("a:1", "i1", Timestamp::now()));
}

#[test]
fn a_sink_outliving_its_recorder_drops_records_quietly() {
    let sink = SessionRecorder::start(None, WEEK).sink();

    sink.record(item("a:1", "i1", Timestamp::now()));
}

#[test]
fn the_database_lives_in_the_configured_or_default_data_directory() {
    let default = std::env::temp_dir().join("default-data");
    let configured = std::env::temp_dir().join("configured-data");
    let toml = format!("[storage]\ndata_dir = {:?}\n", configured.to_str().unwrap());

    assert_eq!(
        database_path(&Config::default(), Some(default.clone())),
        Some(default.join(DATABASE_FILE))
    );
    assert_eq!(
        database_path(&Config::from_toml("t.toml", &toml).unwrap(), Some(default)),
        Some(configured.join(DATABASE_FILE))
    );
    assert_eq!(database_path(&Config::default(), None), None);
}

#[test]
fn stopping_writes_queued_records_even_while_another_sink_is_alive() {
    let path = scratch_db("live-sink");
    let now = Timestamp::now();
    let recorder = SessionRecorder::start(Some(path.clone()), WEEK);
    let sink = recorder.sink();
    for n in 0..5 {
        sink.record(item("a:1", &format!("i{n}"), now));
    }

    recorder.stop();
    sink.record(item("a:1", "after-stop", now));

    let items = Database::open(&path)
        .unwrap()
        .load_items(&SessionId::new("a:1"))
        .unwrap();
    let ids: Vec<_> = items
        .iter()
        .map(|i| i.item_id.as_str().to_string())
        .collect();
    assert_eq!(ids, ["i0", "i1", "i2", "i3", "i4"]);
}
