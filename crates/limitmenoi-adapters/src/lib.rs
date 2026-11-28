//! Agent-specific integration logic for LimitMeNoi.
//!
//! The only crate that may contain knowledge of a particular coding agent
//! (dependency rule 3 in `docs/architecture/workspace-and-crates.md`).
//!
//! Phase 1 establishes the crate boundary only; adapters arrive in Phase 3.

// The crate graph (workspace-and-crates.md) is fixed in Phase 1, before code uses it.
use limitmenoi_core as _;
