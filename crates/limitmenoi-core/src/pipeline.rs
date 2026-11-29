//! The pipeline contract (OQ-04): [`Stage`], [`StagedPipeline`] and [`EventSink`].

use std::fmt;

use crate::model::{AppliedOperation, ContentItem, ContentKind, ItemId, SessionId};
use crate::policy::{Exclusion, PolicyResolver, ResolvedPolicy};

/// Read-only information every stage receives about the item being processed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageContext {
    /// Item identifier.
    pub item_id: ItemId,
    /// Session the item belongs to.
    pub session_id: SessionId,
    /// What kind of content this is.
    pub kind: ContentKind,
    /// The policy resolved for this item: level, enabled rules and the
    /// protected lines no stage may lose.
    pub policy: ResolvedPolicy,
}

/// What a stage returns on success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageOutput {
    /// The content after this stage.
    pub content: String,
    /// Operations this stage applied (empty if it changed nothing).
    pub applied: Vec<AppliedOperation>,
}

impl StageOutput {
    /// Output that passes `content` on unchanged.
    pub fn unchanged(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            applied: Vec::new(),
        }
    }
}

/// A stage failure. Never reaches the agent: the pipeline fails open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageError {
    message: String,
}

impl StageError {
    /// Creates an error with a diagnostic message. The message must not
    /// contain content bodies.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// The diagnostic message.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for StageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StageError {}

/// One pipeline stage. Implementations live in `limitmenoi-engine`.
///
/// Stages must be deterministic: the same context and content must always
/// produce the same output, with no randomness or wall-clock dependence.
pub trait Stage: Send + Sync {
    /// Stable stage name, used in events and applied operations.
    fn name(&self) -> &'static str;

    /// Transforms `content`. Returning an error makes the whole pipeline pass
    /// the original content through unchanged.
    fn apply(&self, ctx: &StageContext, content: &str) -> Result<StageOutput, StageError>;
}

/// Why an item was returned unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassThroughReason {
    /// A stage returned an error (or, at the runtime boundary, panicked).
    StageError {
        /// Name of the failing stage, if known.
        stage: Option<&'static str>,
    },
    /// The optimization exceeded `service.optimization_timeout`.
    Timeout,
    /// The input exceeded `security.max_input_bytes`.
    InputTooLarge,
    /// The service was draining or stopped when the item arrived.
    ShuttingDown,
    /// A `[policy.exclusions]` entry matched; no stage ran.
    Excluded(Exclusion),
}

/// The result kind of one optimization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// All stages ran; `optimized` holds their output.
    Optimized,
    /// The original content was returned unchanged.
    PassedThrough(PassThroughReason),
}

/// The pipeline's answer for one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizationResult {
    /// The content as received.
    pub original: String,
    /// The content to return to the agent.
    pub optimized: String,
    /// Operations applied, in stage order. Empty on pass-through.
    pub applied: Vec<AppliedOperation>,
    /// Whether the item was optimized or passed through.
    pub outcome: Outcome,
}

impl OptimizationResult {
    /// The fail-open result: the original content, unchanged. The runtime uses
    /// this for timeouts and panics so every pass-through looks the same.
    pub fn pass_through(original: impl Into<String>, reason: PassThroughReason) -> Self {
        let original = original.into();
        Self {
            optimized: original.clone(),
            original,
            applied: Vec::new(),
            outcome: Outcome::PassedThrough(reason),
        }
    }
}

/// Events published by the Core. They carry identifiers only, never content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreEvent {
    /// An item entered the pipeline.
    ItemReceived {
        /// Item identifier.
        item: ItemId,
    },
    /// An item was optimized by all stages.
    ItemOptimized {
        /// Item identifier.
        item: ItemId,
    },
    /// An item was returned unchanged.
    ItemPassedThrough {
        /// Item identifier.
        item: ItemId,
        /// Why it was passed through.
        reason: PassThroughReason,
    },
}

/// Receives [`CoreEvent`]s. The runtime implements it with an async channel.
pub trait EventSink: Send + Sync {
    /// Publishes one event. Must not block for long or panic.
    fn emit(&self, event: CoreEvent);
}

/// Synchronous orchestrator: runs stages in a fixed order and fails open.
pub struct StagedPipeline {
    resolver: PolicyResolver,
    stages: Vec<Box<dyn Stage>>,
    events: Box<dyn EventSink>,
}

impl StagedPipeline {
    /// Builds a pipeline that resolves each item's policy with `resolver`
    /// and runs `stages` in the given order.
    pub fn new(
        resolver: PolicyResolver,
        stages: Vec<Box<dyn Stage>>,
        events: Box<dyn EventSink>,
    ) -> Self {
        Self {
            resolver,
            stages,
            events,
        }
    }

    /// Names of the stages, in execution order.
    pub fn stage_names(&self) -> Vec<&'static str> {
        self.stages.iter().map(|s| s.name()).collect()
    }

    /// Optimizes one item. Never returns an error: if any stage fails, the
    /// original content is returned unchanged with a pass-through outcome.
    ///
    /// Logging carries identifiers only; content is never logged.
    pub fn optimize(&self, item: ContentItem) -> OptimizationResult {
        let span = tracing::debug_span!(
            "optimize",
            item_id = %item.id,
            session_id = %item.session_id,
            kind = ?item.kind,
        );
        let _guard = span.enter();
        self.events.emit(CoreEvent::ItemReceived {
            item: item.id.clone(),
        });

        let policy = self.resolver.resolve(&item);
        tracing::debug!(
            level = ?policy.level,
            protected_lines = policy.protected.lines().len(),
            "policy resolved"
        );
        if let Some(exclusion) = policy.excluded {
            let reason = PassThroughReason::Excluded(exclusion);
            self.events.emit(CoreEvent::ItemPassedThrough {
                item: item.id,
                reason: reason.clone(),
            });
            return OptimizationResult::pass_through(item.body, reason);
        }

        let ctx = StageContext {
            item_id: item.id,
            session_id: item.session_id,
            kind: item.kind,
            policy,
        };

        match self.run_stages(&ctx, &item.body) {
            Ok((optimized, applied)) => {
                tracing::debug!(operations = applied.len(), "item optimized");
                self.events
                    .emit(CoreEvent::ItemOptimized { item: ctx.item_id });
                OptimizationResult {
                    original: item.body,
                    optimized,
                    applied,
                    outcome: Outcome::Optimized,
                }
            }
            Err(failed_stage) => {
                let reason = PassThroughReason::StageError {
                    stage: Some(failed_stage),
                };
                self.events.emit(CoreEvent::ItemPassedThrough {
                    item: ctx.item_id,
                    reason: reason.clone(),
                });
                OptimizationResult::pass_through(item.body, reason)
            }
        }
    }

    /// Runs every stage in order. A stage whose output loses or changes a
    /// protected line has its change discarded. On the first error, logs a
    /// warning and returns the failing stage's name; no partial result is
    /// kept.
    fn run_stages(
        &self,
        ctx: &StageContext,
        body: &str,
    ) -> Result<(String, Vec<AppliedOperation>), &'static str> {
        let mut content = body.to_string();
        let mut applied = Vec::new();
        for stage in &self.stages {
            let _stage = tracing::trace_span!("stage", stage = stage.name()).entered();
            match stage.apply(ctx, &content) {
                Ok(out) if !ctx.policy.protected.preserved_in(&out.content) => {
                    // A stage bug: the change is discarded and the item
                    // continues with the previous text.
                    tracing::warn!(
                        item_id = %ctx.item_id,
                        session_id = %ctx.session_id,
                        stage = stage.name(),
                        "stage changed a protected line; its change is discarded"
                    );
                }
                Ok(out) => {
                    tracing::trace!(operations = out.applied.len(), "stage applied");
                    content = out.content;
                    applied.extend(out.applied);
                }
                Err(error) => {
                    // StageError messages must not contain content (see
                    // StageError::new). IDs are repeated here because the
                    // optimize span is disabled at the warn level.
                    tracing::warn!(
                        item_id = %ctx.item_id,
                        session_id = %ctx.session_id,
                        stage = stage.name(),
                        error = %error,
                        "stage failed; passing original content through"
                    );
                    return Err(stage.name());
                }
            }
        }
        Ok((content, applied))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PolicyLevel;
    use crate::policy::{Exclusion, PolicyResolver};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Recorder(Arc<Mutex<Vec<CoreEvent>>>);

    impl Recorder {
        fn events(&self) -> Vec<CoreEvent> {
            self.0.lock().unwrap().clone()
        }
    }

    impl EventSink for Recorder {
        fn emit(&self, event: CoreEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    /// Appends a marker so stage order is visible in the output.
    struct Append(&'static str);

    impl Stage for Append {
        fn name(&self) -> &'static str {
            self.0
        }
        fn apply(&self, _ctx: &StageContext, content: &str) -> Result<StageOutput, StageError> {
            Ok(StageOutput {
                content: format!("{content}|{}", self.0),
                applied: vec![AppliedOperation {
                    stage: self.0,
                    operation: format!("append-{}", self.0),
                }],
            })
        }
    }

    struct Fail;

    impl Stage for Fail {
        fn name(&self) -> &'static str {
            "fail"
        }
        fn apply(&self, _ctx: &StageContext, _content: &str) -> Result<StageOutput, StageError> {
            Err(StageError::new("injected failure"))
        }
    }

    /// Records the context it was given.
    struct Spy(Arc<Mutex<Vec<StageContext>>>);

    impl Stage for Spy {
        fn name(&self) -> &'static str {
            "spy"
        }
        fn apply(&self, ctx: &StageContext, content: &str) -> Result<StageOutput, StageError> {
            self.0.lock().unwrap().push(ctx.clone());
            Ok(StageOutput::unchanged(content))
        }
    }

    fn item(body: &str) -> ContentItem {
        ContentItem {
            id: ItemId::new("item-1"),
            session_id: SessionId::new("test:session-1"),
            kind: ContentKind::TestResult,
            body: body.to_string(),
            source: Default::default(),
        }
    }

    fn pipeline(stages: Vec<Box<dyn Stage>>, rec: &Recorder) -> StagedPipeline {
        at_level(PolicyLevel::Balanced, stages, rec)
    }

    fn at_level(level: PolicyLevel, stages: Vec<Box<dyn Stage>>, rec: &Recorder) -> StagedPipeline {
        StagedPipeline::new(PolicyResolver::fixed(level), stages, Box::new(rec.clone()))
    }

    /// A stage that rewrites the content with a plain function.
    struct Rewrite(&'static str, fn(&str) -> String);

    impl Stage for Rewrite {
        fn name(&self) -> &'static str {
            self.0
        }
        fn apply(&self, _ctx: &StageContext, content: &str) -> Result<StageOutput, StageError> {
            Ok(StageOutput {
                content: (self.1)(content),
                applied: vec![AppliedOperation {
                    stage: self.0,
                    operation: self.0.to_string(),
                }],
            })
        }
    }

    fn drop_error_lines(content: &str) -> String {
        content
            .lines()
            .filter(|l| !l.contains("error"))
            .collect::<Vec<_>>()
            .join(
                "
",
            )
    }

    fn append_ok(content: &str) -> String {
        format!("{content}|ok")
    }

    #[test]
    fn excluded_items_skip_every_stage() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let rec = Recorder::default();
        let config = crate::config::Config::from_toml(
            "test.toml",
            "[policy.exclusions]
content_kinds = [\"test_result\"]
",
        )
        .unwrap();
        let p = StagedPipeline::new(
            PolicyResolver::new(&config).unwrap(),
            vec![Box::new(Spy(calls.clone())), Box::new(Append("x"))],
            Box::new(rec.clone()),
        );

        let r = p.optimize(item("error: boom"));

        let reason = PassThroughReason::Excluded(Exclusion::ContentKind);
        assert_eq!(r.optimized, "error: boom");
        assert_eq!(r.outcome, Outcome::PassedThrough(reason.clone()));
        assert!(calls.lock().unwrap().is_empty(), "no stage may run");
        assert!(rec.events().contains(&CoreEvent::ItemPassedThrough {
            item: ItemId::new("item-1"),
            reason,
        }));
    }

    #[test]
    fn a_stage_that_drops_a_protected_line_is_discarded() {
        for level in [
            PolicyLevel::Safe,
            PolicyLevel::Balanced,
            PolicyLevel::Advanced,
        ] {
            let p = at_level(
                level,
                vec![
                    Box::new(Rewrite("drop", drop_error_lines)),
                    Box::new(Rewrite("ok", append_ok)),
                ],
                &Recorder::default(),
            );

            let r = p.optimize(item(
                "error: boom
noise
noise",
            ));

            assert_eq!(
                r.optimized,
                "error: boom
noise
noise|ok",
                "{level:?}"
            );
            let stages: Vec<_> = r.applied.iter().map(|o| o.stage).collect();
            assert_eq!(stages, ["ok"], "{level:?}");
            assert_eq!(r.outcome, Outcome::Optimized);
        }
    }

    #[test]
    fn a_stage_that_edits_a_protected_line_is_discarded() {
        fn tag(content: &str) -> String {
            content.replace("error: boom", "error: boom [x2]")
        }
        let p = pipeline(vec![Box::new(Rewrite("tag", tag))], &Recorder::default());

        let r = p.optimize(item(
            "error: boom
noise",
        ));

        assert_eq!(
            r.optimized,
            "error: boom
noise"
        );
        assert!(r.applied.is_empty());
    }

    #[test]
    fn collapsing_identical_protected_lines_is_kept() {
        fn collapse(_: &str) -> String {
            "error: boom
[repeated 2 times]"
                .to_string()
        }
        let p = pipeline(
            vec![Box::new(Rewrite("collapse", collapse))],
            &Recorder::default(),
        );

        let r = p.optimize(item(
            "error: boom
error: boom",
        ));

        assert_eq!(
            r.optimized,
            "error: boom
[repeated 2 times]"
        );
        assert_eq!(r.applied.len(), 1);
    }

    #[test]
    fn empty_and_unterminated_input_pass_the_protection_check() {
        let p = pipeline(vec![Box::new(Spy(Arc::default()))], &Recorder::default());

        for body in ["", "error: x"] {
            let r = p.optimize(item(body));
            assert_eq!(r.optimized, body);
            assert_eq!(r.outcome, Outcome::Optimized);
        }
    }

    #[test]
    fn converting_crlf_to_lf_keeps_protected_lines() {
        fn to_lf(content: &str) -> String {
            content.replace("\r\n", "\n")
        }
        let p = pipeline(vec![Box::new(Rewrite("lf", to_lf))], &Recorder::default());

        let r = p.optimize(item("error: boom\r\nnoise\r\n"));

        assert_eq!(r.optimized, "error: boom\nnoise\n");
        assert_eq!(r.applied.len(), 1);
    }

    #[test]
    fn pipeline_is_deterministic_with_protection() {
        let p = pipeline(
            vec![
                Box::new(Rewrite("drop", drop_error_lines)),
                Box::new(Rewrite("ok", append_ok)),
            ],
            &Recorder::default(),
        );
        let input = "error: boom
noise";

        assert_eq!(p.optimize(item(input)), p.optimize(item(input)));
    }

    #[test]
    fn runs_stages_in_order_and_collects_operations() {
        let rec = Recorder::default();
        let p = pipeline(vec![Box::new(Append("a")), Box::new(Append("b"))], &rec);

        let r = p.optimize(item("x"));

        assert_eq!(r.original, "x");
        assert_eq!(r.optimized, "x|a|b");
        assert_eq!(r.outcome, Outcome::Optimized);
        let ops: Vec<_> = r.applied.iter().map(|o| o.operation.as_str()).collect();
        assert_eq!(ops, ["append-a", "append-b"]);
        assert_eq!(p.stage_names(), ["a", "b"]);
    }

    #[test]
    fn stage_error_returns_original_unchanged() {
        let rec = Recorder::default();
        let p = pipeline(
            vec![Box::new(Append("a")), Box::new(Fail), Box::new(Append("b"))],
            &rec,
        );
        let original = "error[E0308]: mismatched types\n --> src/main.rs:2:5";

        let r = p.optimize(item(original));

        assert_eq!(r.optimized, original);
        assert_eq!(r.original, original);
        assert!(
            r.applied.is_empty(),
            "no partial operations on pass-through"
        );
        assert_eq!(
            r.outcome,
            Outcome::PassedThrough(PassThroughReason::StageError {
                stage: Some("fail")
            })
        );
    }

    #[test]
    fn stages_after_a_failure_do_not_run() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let rec = Recorder::default();
        let p = pipeline(vec![Box::new(Fail), Box::new(Spy(seen.clone()))], &rec);

        p.optimize(item("x"));

        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn every_stage_receives_the_item_context_and_policy() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let rec = Recorder::default();
        let p = at_level(
            PolicyLevel::Safe,
            vec![Box::new(Spy(seen.clone())), Box::new(Spy(seen.clone()))],
            &rec,
        );

        p.optimize(item("x"));

        let expected = StageContext {
            item_id: ItemId::new("item-1"),
            session_id: SessionId::new("test:session-1"),
            kind: ContentKind::TestResult,
            policy: PolicyResolver::fixed(PolicyLevel::Safe).resolve(&item("x")),
        };
        assert_eq!(*seen.lock().unwrap(), [expected.clone(), expected]);
    }

    #[test]
    fn is_deterministic() {
        let rec = Recorder::default();
        let p = pipeline(vec![Box::new(Append("a")), Box::new(Append("b"))], &rec);

        assert_eq!(p.optimize(item("same")), p.optimize(item("same")));
    }

    #[test]
    fn empty_pipeline_returns_content_unchanged() {
        let rec = Recorder::default();
        let p = pipeline(Vec::new(), &rec);

        let r = p.optimize(item("x"));

        assert_eq!(r.optimized, "x");
        assert!(r.applied.is_empty());
        assert_eq!(r.outcome, Outcome::Optimized);
    }

    #[test]
    fn emits_received_then_optimized() {
        let rec = Recorder::default();
        let p = pipeline(vec![Box::new(Append("a"))], &rec);

        p.optimize(item("x"));

        let id = ItemId::new("item-1");
        assert_eq!(
            rec.events(),
            [
                CoreEvent::ItemReceived { item: id.clone() },
                CoreEvent::ItemOptimized { item: id },
            ]
        );
    }

    #[test]
    fn emits_passed_through_on_stage_error() {
        let rec = Recorder::default();
        let p = pipeline(vec![Box::new(Fail)], &rec);

        p.optimize(item("x"));

        let id = ItemId::new("item-1");
        assert_eq!(
            rec.events(),
            [
                CoreEvent::ItemReceived { item: id.clone() },
                CoreEvent::ItemPassedThrough {
                    item: id,
                    reason: PassThroughReason::StageError {
                        stage: Some("fail")
                    },
                },
            ]
        );
    }

    #[test]
    fn events_never_carry_content() {
        let rec = Recorder::default();
        let secret = "API_KEY=sk-test-not-a-real-key";
        let p = pipeline(vec![Box::new(Append("a")), Box::new(Fail)], &rec);

        p.optimize(item(secret));

        let dump = format!("{:?}", rec.events());
        assert!(!dump.contains(secret), "event leaked content: {dump}");
    }

    #[test]
    fn pass_through_constructor_matches_pipeline_pass_through() {
        let r = OptimizationResult::pass_through("x", PassThroughReason::Timeout);

        assert_eq!(r.original, "x");
        assert_eq!(r.optimized, "x");
        assert!(r.applied.is_empty());
        assert_eq!(
            r.outcome,
            Outcome::PassedThrough(PassThroughReason::Timeout)
        );
    }
}
