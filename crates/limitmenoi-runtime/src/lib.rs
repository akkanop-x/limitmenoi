//! The LimitMeNoi background service.
//!
//! Wires adapters, core, engine and storage together, owns the service
//! lifecycle, enforces the optimization timeout and panic isolation
//! (fail-open), and is the only crate that opens sockets, pipes or HTTP
//! listeners (dependency rule 4 in `docs/architecture/workspace-and-crates.md`).
//!
//! Phase 1 establishes the crate boundary; the lifecycle arrives in a later
//! Phase 1 change.

// The crate graph (workspace-and-crates.md) is fixed in Phase 1, before code uses it.
use limitmenoi_adapters as _;
use limitmenoi_core as _;
use limitmenoi_engine as _;
use limitmenoi_storage as _;
