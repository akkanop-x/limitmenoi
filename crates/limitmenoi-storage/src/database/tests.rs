use std::path::PathBuf;

use limitmenoi_core::session::{
    ItemOutcome, ItemRecord, PurgeFilter, RecordedOperation, SessionRecord, SessionState,
    SessionStore, Timestamp,
};
use limitmenoi_core::{ContentKind, ItemId, OptimizationResult, PassThroughReason, SessionId};

use super::*;

fn scratch_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("limitmenoi-storage-tests")
        .join(format!("db-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn at(millis: u64) -> Timestamp {
    Timestamp::from_millis(millis)
}

fn session(id: &str, last_active: u64) -> SessionRecord {
    SessionRecord::new(SessionId::new(id), at(last_active))
}

fn item(session: &str, id: &str) -> ItemRecord {
    ItemRecord {
        session_id: SessionId::new(session),
        item_id: ItemId::new(id),
        kind: ContentKind::TestResult,
        recorded_at: at(42),
        outcome: ItemOutcome::Timeout,
        original_bytes: 1_000,
        optimized_bytes: 1_000,
        operations: vec![
            RecordedOperation {
                stage: "dedup".to_string(),
                operation: "exact".to_string(),
            },
            RecordedOperation {
                stage: "filter".to_string(),
                operation: "drop_progress".to_string(),
            },
        ],
    }
}

fn memory() -> Database {
    Database::open_in_memory().unwrap()
}

#[test]
fn sessions_round_trip_and_saving_again_replaces() {
    let mut db = memory();
    let mut record = session("claude_code:1", 10);
    db.save_session(&record).unwrap();

    record.state = SessionState::Ended;
    record.ended_at = Some(at(20));
    record.last_active_at = at(20);
    db.save_session(&record).unwrap();

    assert_eq!(db.load_sessions().unwrap(), [record]);
}

#[test]
fn items_round_trip_in_append_order_with_their_operations() {
    let mut db = memory();
    let first = item("a:1", "i1");
    let mut second = item("a:1", "i2");
    second.operations.clear();
    second.outcome = ItemOutcome::Optimized;

    db.record_item(&session("a:1", 0), &first).unwrap();
    db.record_item(&session("a:1", 1), &second).unwrap();

    assert_eq!(
        db.load_items(&SessionId::new("a:1")).unwrap(),
        [first, second]
    );
}

#[test]
fn recording_an_item_saves_its_session_too() {
    let mut db = memory();
    let mut record = session("a:1", 5);
    db.record_item(&record, &item("a:1", "i1")).unwrap();
    assert_eq!(db.load_sessions().unwrap(), [record.clone()]);

    record.last_active_at = at(9);
    db.record_item(&record, &item("a:1", "i2")).unwrap();

    assert_eq!(db.load_sessions().unwrap(), [record]);
    assert_eq!(db.count_rows("items"), 2);
}

#[test]
fn an_item_that_does_not_match_its_session_is_rejected_whole() {
    let mut db = memory();

    assert!(
        db.record_item(&session("a:1", 0), &item("a:other", "i1"))
            .is_err()
    );
    assert_eq!(db.count_rows("sessions"), 0);
    assert_eq!(db.count_rows("items"), 0);
}

#[test]
fn an_item_that_cannot_be_decoded_is_skipped_on_load() {
    let mut db = memory();
    db.record_item(&session("a:1", 0), &item("a:1", "good"))
        .unwrap();
    db.record_item(&session("a:1", 0), &item("a:1", "bad"))
        .unwrap();
    db.corrupt_item_kind("bad");

    let loaded = db.load_items(&SessionId::new("a:1")).unwrap();

    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].item_id, ItemId::new("good"));
}

#[test]
fn purging_inactive_sessions_removes_their_items_too() {
    let mut db = memory();
    db.record_item(&session("a:old", 5), &item("a:old", "i1"))
        .unwrap();
    db.record_item(&session("a:edge", 10), &item("a:edge", "i2"))
        .unwrap();

    assert_eq!(db.purge_inactive_before(at(10)).unwrap(), 1);

    let ids: Vec<_> = db
        .load_sessions()
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(ids, [SessionId::new("a:edge")]);
    assert!(db.load_items(&SessionId::new("a:old")).unwrap().is_empty());
    assert_eq!(db.count_rows("items"), 1);
    assert_eq!(db.count_rows("item_operations"), 2);
}

#[test]
fn purge_on_request_removes_one_session_or_all() {
    let mut db = memory();
    for id in ["a:1", "a:2", "a:3"] {
        db.record_item(&session(id, 0), &item(id, "i")).unwrap();
    }

    let one = PurgeFilter::Session(SessionId::new("a:1"));
    assert_eq!(db.purge(&one).unwrap(), 1);
    assert_eq!(db.purge(&one).unwrap(), 0);
    assert_eq!(db.load_sessions().unwrap().len(), 2);

    assert_eq!(db.purge(&PurgeFilter::All).unwrap(), 2);
    assert_eq!(db.count_rows("sessions"), 0);
    assert_eq!(db.count_rows("items"), 0);
    assert_eq!(db.count_rows("item_operations"), 0);
}

#[test]
fn a_record_that_cannot_be_decoded_is_skipped_on_load() {
    let mut db = memory();
    db.save_session(&session("a:good", 1)).unwrap();
    db.save_session(&session("a:bad", 1)).unwrap();
    db.corrupt_session_state("a:bad");

    let loaded = db.load_sessions().unwrap();

    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].id, SessionId::new("a:good"));
}

#[test]
fn open_creates_the_directory_and_data_survives_reopening() {
    let dir = scratch_dir("reopen");
    let path = dir.join("nested").join(DATABASE_FILE);
    {
        let mut db = Database::open(&path).unwrap();
        db.record_item(&session("a:1", 3), &item("a:1", "i1"))
            .unwrap();
        assert_eq!(db.pragma_text("journal_mode"), "wal");
        assert_eq!(db.pragma_text("secure_delete"), "1");
    }

    let mut db = Database::open(&path).unwrap();

    assert_eq!(db.load_sessions().unwrap(), [session("a:1", 3)]);
    assert_eq!(db.load_items(&SessionId::new("a:1")).unwrap().len(), 1);
}

#[test]
fn a_database_from_a_newer_version_is_refused() {
    let dir = scratch_dir("newer");
    let path = dir.join(DATABASE_FILE);
    Database::open(&path)
        .unwrap()
        .set_schema_version(SCHEMA_VERSION + 1);

    let err = Database::open(&path).unwrap_err();

    assert!(err.to_string().contains("newer"), "{err}");
}

#[test]
fn the_database_file_never_contains_content() {
    let dir = scratch_dir("privacy");
    let path = dir.join(DATABASE_FILE);
    let result = OptimizationResult::pass_through(
        "error[E0308]: mismatched types\nAPI_KEY=sk-test-not-a-real-key",
        PassThroughReason::Timeout,
    );
    {
        let mut db = Database::open(&path).unwrap();
        let record = ItemRecord::new(
            SessionId::new("a:1"),
            ItemId::new("i1"),
            ContentKind::BuildLog,
            &result,
            at(1),
        );
        db.record_item(&session("a:1", 0), &record).unwrap();
    }

    let bytes = std::fs::read(&path).unwrap();
    let text = String::from_utf8_lossy(&bytes);

    assert!(text.contains("a:1"), "expected the session in the file");
    assert!(
        !text.contains("sk-test"),
        "content reached the database file"
    );
    assert!(!text.contains("mismatched types"));
}

#[cfg(unix)]
#[test]
fn new_directories_and_the_file_are_private_to_the_owner() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch_dir("permissions");
    let path = dir.join("data").join(DATABASE_FILE);

    drop(Database::open(&path).unwrap());

    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(path.parent().unwrap()), 0o700);
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&path), 0o600);
}

#[cfg(unix)]
#[test]
fn an_existing_database_file_is_made_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch_dir("loose");
    let path = dir.join(DATABASE_FILE);
    drop(Database::open(&path).unwrap());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

    drop(Database::open(&path).unwrap());

    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn an_explicit_purge_leaves_no_session_in_the_files() {
    let dir = scratch_dir("purge-files");
    let path = dir.join(DATABASE_FILE);
    let mut db = Database::open(&path).unwrap();
    db.record_item(&session("a:purge-me", 0), &item("a:purge-me", "i1"))
        .unwrap();

    assert_eq!(db.purge(&PurgeFilter::All).unwrap(), 1);

    // Checked while the connection is still open, with its log on disk.
    for file in std::fs::read_dir(&dir).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("a:purge-me"));
    }
}

#[test]
fn opening_a_current_database_twice_at_once_works() {
    let dir = scratch_dir("two-openers");
    let path = dir.join(DATABASE_FILE);
    let _first = Database::open(&path).unwrap();

    let second = Database::open(&path);

    assert!(second.is_ok(), "{:?}", second.err());
}

#[test]
fn a_purge_reports_whether_the_log_was_cleared() {
    let dir = scratch_dir("checkpoint");
    let path = dir.join(DATABASE_FILE);
    let mut db = Database::open(&path).unwrap();
    db.record_item(&session("a:1", 0), &item("a:1", "i1"))
        .unwrap();
    db.record_item(&session("a:2", 0), &item("a:2", "i2"))
        .unwrap();

    let one = PurgeFilter::Session(SessionId::new("a:1"));
    let quiet = db.purge_with_report(&one).unwrap();
    assert_eq!(quiet.deleted, 1);
    assert!(quiet.log_cleared);

    // Another process reading (the running service) keeps the log in use.
    let reader = Database::open(&path).unwrap();
    reader.begin_read();
    let busy = db.purge_with_report(&PurgeFilter::All).unwrap();
    assert_eq!(busy.deleted, 1);
    assert!(!busy.log_cleared);
}
