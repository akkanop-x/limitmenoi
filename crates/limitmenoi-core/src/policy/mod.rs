//! Policy resolution (`docs/architecture/subsystems/policy-engine.md`).

mod glob;
mod resolve;
#[cfg(test)]
mod tests;

pub use glob::{CommandGlob, PathGlob};
pub use resolve::{Exclusion, PolicyResolver, ResolvedPolicy};
