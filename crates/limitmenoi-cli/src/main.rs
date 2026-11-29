//! `limitmenoi` command-line entry point.
//!
//! Commands (start/stop/status, config validation, reports, purge) arrive with
//! the service lifecycle in a later Phase 1 change.

// Links the runtime so the dependency graph is exercised by every build.
use limitmenoi_runtime as _;

fn main() {
    println!(
        "limitmenoi {} (pre-development: no commands are implemented yet)",
        env!("CARGO_PKG_VERSION")
    );
}
