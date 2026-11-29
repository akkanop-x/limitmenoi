//! The pipeline contract (OQ-04): [`Stage`], [`StagedPipeline`] and [`EventSink`].

use std::fmt;

use crate::model::{AppliedOperation, ContentItem, ContentKind, ItemId, PolicyLevel, SessionId};

/// Read-only information every stage receives about the item being processed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageContext {
    /// Item identifier.
    pub item_id: ItemId,
    /// Session the item belongs to.
    pub session_id: SessionId,
    /// What kind of content this is.
    pub kind: ContentKind,
    /// The policy level the pipeline runs at.
    pub policy: PolicyLevel,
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
    policy: PolicyLevel,
    stages: Vec<Box<dyn Stage>>,
    events: Box<dyn EventSink>,
}

impl StagedPipeline {
    /// Builds a pipeline that runs `stages` in the given order at `policy`.
    pub fn new(
        policy: PolicyLevel,
        stages: Vec<Box<dyn Stage>>,
        events: Box<dyn EventSink>,
    ) -> Self {
        Self {
            policy,
            stages,
            events,
        }
    }

    /// The policy level this pipeline runs at.
    pub fn policy(&self) -> PolicyLevel {
        self.policy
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
            policy = ?self.policy,
        );
        let _guard = span.enter();
        self.events.emit(CoreEvent::ItemReceived {
            item: item.id.clone(),
        });

        let ctx = StageContext {
            item_id: item.id,
            session_id: item.session_id,
            kind: item.kind,
            policy: self.policy,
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

    /// Runs every stage in order. On the first error, logs a warning and
    /// returns the failing stage's name; no partial result is kept.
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
        }
    }

    fn pipeline(stages: Vec<Box<dyn Stage>>, rec: &Recorder) -> StagedPipeline {
        StagedPipeline::new(PolicyLevel::Balanced, stages, Box::new(rec.clone()))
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
        let p = StagedPipeline::new(
            PolicyLevel::Safe,
            vec![Box::new(Spy(seen.clone())), Box::new(Spy(seen.clone()))],
            Box::new(rec),
        );

        p.optimize(item("x"));

        let expected = StageContext {
            item_id: ItemId::new("item-1"),
            session_id: SessionId::new("test:session-1"),
            kind: ContentKind::TestResult,
            policy: PolicyLevel::Safe,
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

    /// Runs `f` with a subscriber that captures log lines at `level` and above.
    fn capture_logs(level: tracing::Level, f: impl FnOnce()) -> String {
        #[derive(Clone, Default)]
        struct Buf(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Buf {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let buf = Buf::default();
        let writer = buf.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(level)
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        // tracing caches callsite interest process-wide; a test that hit a
        // callsite with no subscriber may have cached it as disabled. Run
        // captures one at a time and rebuild the cache under this subscriber.
        static CAPTURE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _serial = CAPTURE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tracing::subscriber::with_default(subscriber, || {
            tracing::callsite::rebuild_interest_cache();
            f()
        });
        String::from_utf8(buf.0.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn stage_error_logs_a_warning_with_item_stage_and_reason() {
        let rec = Recorder::default();
        let p = pipeline(vec![Box::new(Fail)], &rec);

        // At WARN the optimize span is disabled, so the event itself must
        // carry the identifiers.
        let logs = capture_logs(tracing::Level::WARN, || {
            p.optimize(item("x"));
        });

        let warn = logs
            .lines()
            .find(|l| l.contains("WARN"))
            .unwrap_or_else(|| panic!("no warning in:\n{logs}"));
        assert!(warn.contains("item-1"), "{warn}");
        assert!(warn.contains("test:session-1"), "{warn}");
        assert!(warn.contains("fail"), "{warn}");
        assert!(warn.contains("injected failure"), "{warn}");
    }

    #[test]
    fn logs_never_contain_content() {
        let rec = Recorder::default();
        let secret = "API_KEY=sk-test-not-a-real-key";
        let ok = pipeline(vec![Box::new(Append("a"))], &rec);
        let failing = pipeline(vec![Box::new(Append("a")), Box::new(Fail)], &rec);

        let logs = capture_logs(tracing::Level::TRACE, || {
            ok.optimize(item(secret));
            failing.optimize(item(secret));
        });

        assert!(!logs.is_empty(), "expected pipeline logs at TRACE");
        assert!(
            !logs.contains("sk-test"),
            "content leaked into logs:\n{logs}"
        );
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
