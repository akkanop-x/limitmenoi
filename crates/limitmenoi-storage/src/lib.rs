//! Local persistence for LimitMeNoi.
//!
//! SQLite (via Rusqlite, OQ-02) for sessions, optimization history and
//! analytics aggregates, plus filesystem access for configuration. The only
//! crate that touches the database (dependency rule 5 in
//! `docs/architecture/workspace-and-crates.md`); database-library types never
//! appear in its public API.
//!
//! Phase 1 so far provides [`filesystem`] (configuration files); the database
//! arrives in a later Phase 1 change.

pub mod filesystem;

// The crate graph (workspace-and-crates.md) is fixed in Phase 1, before code uses it.
use limitmenoi_core as _;
