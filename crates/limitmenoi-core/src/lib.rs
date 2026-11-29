//! LimitMeNoi Core: the agent-independent domain model and pipeline contract.
//!
//! This crate is synchronous and depends on no other workspace crate and on no
//! async runtime (OQ-04). Concrete stages live in `limitmenoi-engine`;
//! timeouts, panic isolation and the async event channel live in
//! `limitmenoi-runtime`.
//!
//! See `docs/architecture/subsystems/core.md`.

#[macro_use]
mod macros;

pub mod config;
mod model;
mod pipeline;
pub mod policy;
pub mod rules;
pub mod sensitive;
pub mod session;

pub use model::{
    AppliedOperation, ContentItem, ContentKind, ItemId, ItemSource, PolicyLevel, SessionId,
};
pub use pipeline::{
    CoreEvent, EventSink, OptimizationResult, Outcome, PassThroughReason, Stage, StageContext,
    StageError, StageOutput, StagedPipeline,
};
