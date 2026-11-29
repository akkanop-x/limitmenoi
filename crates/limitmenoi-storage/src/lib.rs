//! Local persistence for LimitMeNoi.
//!
//! SQLite (via Rusqlite, OQ-02) for sessions, optimization history and
//! analytics aggregates, plus filesystem access for configuration. The only
//! crate that touches the database (dependency rule 5 in
//! `docs/architecture/workspace-and-crates.md`); database-library types never
//! appear in its public API.
//!
//! - [`database`]: session records and their item records (metadata only).
//! - [`filesystem`]: configuration files and the default data directory.

pub mod database;
pub mod filesystem;
