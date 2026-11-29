//! Content-transforming and measuring algorithms for LimitMeNoi.
//!
//! Hosts deduplication, token estimation and tool-output reduction, and (in
//! `optimizer/`) the implementations of [`limitmenoi_core::Stage`] for each of
//! them. See `docs/architecture/workspace-and-crates.md` and OQ-04.
//!
//! Phase 1 establishes the crate boundary only; algorithms arrive in Phase 2.

// The crate graph (workspace-and-crates.md) is fixed in Phase 1, before code uses it.
use limitmenoi_core as _;
