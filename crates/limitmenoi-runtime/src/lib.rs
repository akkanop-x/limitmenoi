//! The LimitMeNoi background service.
//!
//! Wires adapters, core, engine and storage together, owns the service
//! lifecycle, enforces the optimization timeout and panic isolation
//! (fail-open), and is the only crate that opens sockets, pipes or HTTP
//! listeners (dependency rule 4 in `docs/architecture/workspace-and-crates.md`).
//!
//! Phase 1 provides [`logging`], the [`service`] lifecycle and session
//! recording ([`sessions`]). Transports
//! (local API and IPC) arrive in Phase 3 (OQ-01).

pub mod logging;
pub mod service;
pub mod sessions;

// The crate graph (workspace-and-crates.md) is fixed in Phase 1, before code uses it.
use limitmenoi_adapters as _;
use limitmenoi_engine as _;
