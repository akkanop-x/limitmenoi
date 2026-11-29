//! The core `SessionManager` backed by the SQLite `Database`.

use std::time::Duration;

use limitmenoi_core::session::{
    ItemOutcome, ItemRecord, SessionManager, SessionState, SessionStore, Timestamp,
};
use limitmenoi_core::{ContentKind, ItemId, SessionId};
use limitmenoi_storage::database::{DATABASE_FILE, Database};

const DAY: u64 = 24 * 60 * 60 * 1000;

fn item(session: &str, id: &str, at: u64) -> ItemRecord {
    ItemRecord {
        session_id: SessionId::new(session),
        item_id: ItemId::new(id),
        kind: ContentKind::TerminalOutput,
        recorded_at: Timestamp::from_millis(at),
        outcome: ItemOutcome::Optimized,
        original_bytes: 100,
        optimized_bytes: 60,
        operations: Vec::new(),
    }
}

#[test]
fn sessions_survive_a_restart_and_expired_ones_are_purged_at_start() {
    let dir = std::env::temp_dir()
        .join("limitmenoi-storage-tests")
        .join(format!("persistence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(DATABASE_FILE);
    let retention = Duration::from_millis(7 * DAY);

    {
        let db = Database::open(&path).unwrap();
        let mut sessions = SessionManager::new(Some(Box::new(db)), retention);
        sessions.record(&item("opencode:old", "i0", 0));
        sessions.record(&item("opencode:live", "i1", 6 * DAY));
        sessions.record(&item("opencode:live", "i2", 6 * DAY + 1));
        assert!(sessions.is_persistent());
    }

    let db = Database::open(&path).unwrap();
    let mut sessions = SessionManager::new(Some(Box::new(db)), retention);
    assert_eq!(sessions.recover(Timestamp::from_millis(8 * DAY)), 1);

    let live = SessionId::new("opencode:live");
    assert!(sessions.session(&SessionId::new("opencode:old")).is_none());
    assert_eq!(
        sessions.session(&live).unwrap().state,
        SessionState::Dormant
    );
    assert!(sessions.is_persistent());

    let mut db = Database::open(&path).unwrap();
    let items: Vec<_> = db
        .load_items(&live)
        .unwrap()
        .into_iter()
        .map(|i| i.item_id)
        .collect();
    assert_eq!(items, [ItemId::new("i1"), ItemId::new("i2")]);
    assert!(
        db.load_items(&SessionId::new("opencode:old"))
            .unwrap()
            .is_empty()
    );
}
