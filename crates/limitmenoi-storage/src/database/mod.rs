//! SQLite persistence for session records (OQ-02: Rusqlite, `bundled`).
//!
//! Metadata only: the schema has no column for content bodies. Rusqlite types
//! stay inside this module; callers see [`Database`], [`DatabaseError`] and
//! the [`SessionStore`] trait from `limitmenoi-core`.
//!
//! All calls block. The runtime makes them off the async executor.

#[cfg(test)]
mod tests;

use std::fmt;
use std::path::Path;

use limitmenoi_core::session::{
    ItemOutcome, ItemRecord, PurgeFilter, RecordedOperation, SessionRecord, SessionState,
    SessionStore, StoreError, Timestamp,
};
use limitmenoi_core::{ContentKind, ItemId, SessionId};
use rusqlite::{Connection, Row, TransactionBehavior, params};

/// File name of the database inside `storage.data_dir`.
pub const DATABASE_FILE: &str = "limitmenoi.db";

/// Schema version written to `PRAGMA user_version`.
const SCHEMA_VERSION: i64 = 1;

/// Version 1. `INSERT ... ON CONFLICT DO UPDATE` (not `REPLACE`) is used to
/// save sessions, because `REPLACE` deletes the row and would cascade to its
/// items.
const SCHEMA_V1: &str = "
CREATE TABLE sessions (
    id             TEXT PRIMARY KEY NOT NULL,
    agent          TEXT NOT NULL,
    state          TEXT NOT NULL,
    started_at     INTEGER NOT NULL,
    last_active_at INTEGER NOT NULL,
    ended_at       INTEGER
) STRICT;
CREATE INDEX sessions_by_last_active ON sessions (last_active_at);

CREATE TABLE items (
    id              INTEGER PRIMARY KEY,
    session_id      TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    item_id         TEXT NOT NULL,
    kind            TEXT NOT NULL,
    recorded_at     INTEGER NOT NULL,
    outcome         TEXT NOT NULL,
    original_bytes  INTEGER NOT NULL,
    optimized_bytes INTEGER NOT NULL
) STRICT;
CREATE INDEX items_by_session ON items (session_id);

CREATE TABLE item_operations (
    item      INTEGER NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    position  INTEGER NOT NULL,
    stage     TEXT NOT NULL,
    operation TEXT NOT NULL,
    PRIMARY KEY (item, position)
) STRICT;
";

/// Why the database could not be opened.
#[derive(Debug)]
pub struct DatabaseError(String);

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DatabaseError {}

/// The result of [`Database::purge_with_report`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurgeReport {
    /// Sessions deleted.
    pub deleted: usize,
    /// Whether the write-ahead log was checkpointed and emptied, so no copy
    /// of the deleted records remains in it.
    pub log_cleared: bool,
}

/// The LimitMeNoi database.
#[derive(Debug)]
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Opens (creating if needed) the database at `path`. Missing parent
    /// directories are created private to the owner on Unix (`0700`), and a
    /// new file is created `0600`. Existing directories are left as they are.
    pub fn open(path: &Path) -> Result<Self, DatabaseError> {
        let fail = |e: &dyn fmt::Display| {
            DatabaseError(format!("cannot open database {}: {e}", path.display()))
        };
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            create_private_dir_all(parent).map_err(|e| fail(&e))?;
        }
        create_private_file(path).map_err(|e| fail(&e))?;
        let conn = Connection::open(path).map_err(|e| fail(&e))?;
        Self::init(conn).map_err(|e| fail(&e))
    }

    /// An empty database in memory, for tests and for running without a
    /// data directory.
    pub fn open_in_memory() -> Result<Self, DatabaseError> {
        let fail = |e: &dyn fmt::Display| DatabaseError(format!("cannot open database: {e}"));
        let conn = Connection::open_in_memory().map_err(|e| fail(&e))?;
        Self::init(conn).map_err(|e| fail(&e))
    }

    /// Connection settings, then the schema.
    ///
    /// - `foreign_keys`: deleting a session cascades to its items.
    /// - `journal_mode = WAL` with `synchronous = NORMAL`: one cheap commit
    ///   per item, and readers (the CLI) do not block the service.
    /// - `secure_delete`: purged records are overwritten, not left in free
    ///   pages of the file.
    fn init(conn: Connection) -> Result<Self, String> {
        let text = |e: rusqlite::Error| e.to_string();
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(text)?;
        conn.pragma_update(None, "secure_delete", true)
            .map_err(text)?;
        // In-memory databases report "memory" and ignore WAL.
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))
            .map_err(text)?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(text)?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    /// Creates or checks the schema. When it is not current, the version is
    /// read again inside an `IMMEDIATE` transaction, so two processes opening
    /// a new database at the same time cannot both create the tables.
    fn migrate(&mut self) -> Result<(), String> {
        let text = |e: rusqlite::Error| e.to_string();
        let current: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(text)?;
        if current == SCHEMA_VERSION {
            // Already current: no write lock, so opening never waits for
            // another process that is writing.
            return Ok(());
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(text)?;
        let version: i64 = tx
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(text)?;
        if version > SCHEMA_VERSION {
            return Err(format!(
                "schema version {version} is newer than this build supports ({SCHEMA_VERSION}); upgrade LimitMeNoi"
            ));
        }
        if version < 1 {
            tx.execute_batch(SCHEMA_V1).map_err(text)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)
                .map_err(text)?;
        }
        tx.commit().map_err(text)
    }

    /// Deletes the sessions `filter` selects, with their items, then
    /// checkpoints the write-ahead log so the deleted pages are overwritten in
    /// the database file instead of lingering in the log. Another connection
    /// reading at the same time (a running service) can keep the checkpoint
    /// from completing; the report says whether it did.
    pub fn purge_with_report(&mut self, filter: &PurgeFilter) -> Result<PurgeReport, StoreError> {
        let deleted = match filter {
            PurgeFilter::All => self.conn.execute("DELETE FROM sessions", []),
            PurgeFilter::Session(id) => self
                .conn
                .execute("DELETE FROM sessions WHERE id = ?1", [id.as_str()]),
        }
        .map_err(store_error)?;
        // Row: busy (0 or 1), frames in the log, frames checkpointed. In
        // TRUNCATE mode a completed checkpoint leaves an empty log.
        let log_cleared = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                Ok(row.get::<_, i64>(0)? == 0 && row.get::<_, i64>(1)? <= 0)
            })
            .map_err(store_error)?;
        Ok(PurgeReport {
            deleted,
            log_cleared,
        })
    }

    fn load_operations(&self, item: i64) -> rusqlite::Result<Vec<RecordedOperation>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT stage, operation FROM item_operations WHERE item = ?1 ORDER BY position",
        )?;
        stmt.query_map([item], |row| {
            Ok(RecordedOperation {
                stage: row.get(0)?,
                operation: row.get(1)?,
            })
        })?
        .collect()
    }

    #[cfg(test)]
    fn count_rows(&self, table: &str) -> i64 {
        self.conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[cfg(test)]
    fn corrupt_session_state(&self, id: &str) {
        self.conn
            .execute("UPDATE sessions SET state = 'bogus' WHERE id = ?1", [id])
            .unwrap();
    }

    #[cfg(test)]
    fn corrupt_item_kind(&self, item_id: &str) {
        self.conn
            .execute(
                "UPDATE items SET kind = 'bogus' WHERE item_id = ?1",
                [item_id],
            )
            .unwrap();
    }

    #[cfg(test)]
    fn pragma_text(&self, name: &str) -> String {
        self.conn
            .pragma_query_value(None, name, |row| {
                row.get::<_, rusqlite::types::Value>(0).map(|v| match v {
                    rusqlite::types::Value::Text(t) => t,
                    rusqlite::types::Value::Integer(i) => i.to_string(),
                    other => format!("{other:?}"),
                })
            })
            .unwrap()
    }

    #[cfg(test)]
    fn begin_read(&self) {
        self.conn.execute_batch("BEGIN").unwrap();
        let _: i64 = self
            .conn
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
    }

    #[cfg(test)]
    fn set_schema_version(&self, version: i64) {
        self.conn
            .pragma_update(None, "user_version", version)
            .unwrap();
    }
}

impl SessionStore for Database {
    fn load_sessions(&mut self) -> Result<Vec<SessionRecord>, StoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, agent, state, started_at, last_active_at, ended_at
                 FROM sessions ORDER BY started_at, id",
            )
            .map_err(store_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, decode_session(row)))
            })
            .map_err(store_error)?;
        let mut sessions = Vec::new();
        for row in rows {
            match row.map_err(store_error)? {
                (_, Some(session)) => sessions.push(session),
                (id, None) => tracing::warn!(
                    session_id = ?id,
                    "skipping a stored session record that cannot be decoded"
                ),
            }
        }
        Ok(sessions)
    }

    fn save_session(&mut self, session: &SessionRecord) -> Result<(), StoreError> {
        upsert_session(&self.conn, session).map_err(store_error)
    }

    fn record_item(
        &mut self,
        session: &SessionRecord,
        item: &ItemRecord,
    ) -> Result<(), StoreError> {
        if item.session_id != session.id {
            return Err(StoreError::new("item does not belong to the given session"));
        }
        let tx = self.conn.transaction().map_err(store_error)?;
        upsert_session(&tx, session).map_err(store_error)?;
        tx.execute(
            "INSERT INTO items (session_id, item_id, kind, recorded_at, outcome,
                                original_bytes, optimized_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.session_id.as_str(),
                item.item_id.as_str(),
                item.kind.as_str(),
                to_sql(item.recorded_at.as_millis()),
                item.outcome.as_str(),
                to_sql(item.original_bytes),
                to_sql(item.optimized_bytes),
            ],
        )
        .map_err(store_error)?;
        let row = tx.last_insert_rowid();
        for (position, op) in (0_i64..).zip(&item.operations) {
            tx.execute(
                "INSERT INTO item_operations (item, position, stage, operation)
                 VALUES (?1, ?2, ?3, ?4)",
                params![row, position, op.stage, op.operation],
            )
            .map_err(store_error)?;
        }
        tx.commit().map_err(store_error)
    }

    fn load_items(&mut self, session: &SessionId) -> Result<Vec<ItemRecord>, StoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT id, item_id, kind, recorded_at, outcome, original_bytes, optimized_bytes
                 FROM items WHERE session_id = ?1 ORDER BY id",
            )
            .map_err(store_error)?;
        let rows = stmt
            .query_map([session.as_str()], |row| {
                Ok((row.get::<_, i64>(0)?, decode_item(session, row)))
            })
            .map_err(store_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(store_error)?;
        drop(stmt);
        let mut items = Vec::with_capacity(rows.len());
        for (row, item) in rows {
            let Some(mut item) = item else {
                tracing::warn!(
                    session_id = ?session.as_str(),
                    "skipping a stored item record that cannot be decoded"
                );
                continue;
            };
            item.operations = self.load_operations(row).map_err(store_error)?;
            items.push(item);
        }
        Ok(items)
    }

    fn purge_inactive_before(&mut self, cutoff: Timestamp) -> Result<usize, StoreError> {
        self.conn
            .execute(
                "DELETE FROM sessions WHERE last_active_at < ?1",
                [to_sql(cutoff.as_millis())],
            )
            .map_err(store_error)
    }

    /// See [`Database::purge_with_report`].
    fn purge(&mut self, filter: &PurgeFilter) -> Result<usize, StoreError> {
        self.purge_with_report(filter).map(|report| report.deleted)
    }
}

/// Inserts or updates a session row. `ON CONFLICT DO UPDATE`, not
/// `REPLACE`: `REPLACE` deletes the row, which would cascade to its items.
fn upsert_session(conn: &Connection, session: &SessionRecord) -> rusqlite::Result<()> {
    conn.prepare_cached(
        "INSERT INTO sessions (id, agent, state, started_at, last_active_at, ended_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (id) DO UPDATE SET
             agent = excluded.agent,
             state = excluded.state,
             started_at = excluded.started_at,
             last_active_at = excluded.last_active_at,
             ended_at = excluded.ended_at",
    )?
    .execute(params![
        session.id.as_str(),
        session.agent,
        session.state.as_str(),
        to_sql(session.started_at.as_millis()),
        to_sql(session.last_active_at.as_millis()),
        session.ended_at.map(|t| to_sql(t.as_millis())),
    ])
    .map(drop)
}

/// A session row, or `None` when a value is out of range or unknown.
fn decode_session(row: &Row<'_>) -> Option<SessionRecord> {
    Some(SessionRecord {
        id: SessionId::new(row.get::<_, String>(0).ok()?),
        agent: row.get(1).ok()?,
        state: SessionState::parse(&row.get::<_, String>(2).ok()?)?,
        started_at: timestamp(row.get(3).ok()?)?,
        last_active_at: timestamp(row.get(4).ok()?)?,
        ended_at: match row.get::<_, Option<i64>>(5).ok()? {
            Some(t) => Some(timestamp(t)?),
            None => None,
        },
    })
}

/// An item row without its operations, or `None` when a value is out of
/// range or unknown.
fn decode_item(session: &SessionId, row: &Row<'_>) -> Option<ItemRecord> {
    Some(ItemRecord {
        session_id: session.clone(),
        item_id: ItemId::new(row.get::<_, String>(1).ok()?),
        kind: ContentKind::parse(&row.get::<_, String>(2).ok()?)?,
        recorded_at: timestamp(row.get(3).ok()?)?,
        outcome: ItemOutcome::parse(&row.get::<_, String>(4).ok()?)?,
        original_bytes: u64::try_from(row.get::<_, i64>(5).ok()?).ok()?,
        optimized_bytes: u64::try_from(row.get::<_, i64>(6).ok()?).ok()?,
        operations: Vec::new(),
    })
}

fn timestamp(millis: i64) -> Option<Timestamp> {
    u64::try_from(millis).ok().map(Timestamp::from_millis)
}

/// SQLite integers are signed; values past `i64::MAX` are clamped.
fn to_sql(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn store_error(error: rusqlite::Error) -> StoreError {
    StoreError::new(format!("database: {error}"))
}

#[cfg(unix)]
fn create_private_dir_all(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

#[cfg(not(unix))]
fn create_private_dir_all(dir: &Path) -> std::io::Result<()> {
    // Windows: the default location (%LOCALAPPDATA%) is already private to
    // the user through its inherited ACL.
    std::fs::create_dir_all(dir)
}

/// Creates the file if missing (`0600` on Unix) without truncating it, so
/// SQLite never creates it with the process umask. On Unix an existing file
/// readable by others is tightened to `0600` through the open handle.
fn create_private_file(path: &Path) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        let file = options.open(path)?;
        let mode = file.metadata()?.permissions().mode();
        if mode & 0o077 != 0 {
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        options.open(path).map(drop)
    }
}
