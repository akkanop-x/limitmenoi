//! Logging behavior of `StagedPipeline`.
//!
//! Kept in its own test binary (process): tracing caches callsite interest
//! process-wide, and unit tests that run the pipeline without a subscriber
//! could otherwise cache these callsites as disabled.

use std::io::Write;
use std::sync::{Arc, Mutex};

use limitmenoi_core::policy::PolicyResolver;
use limitmenoi_core::{
    AppliedOperation, ContentItem, ContentKind, CoreEvent, EventSink, ItemId, PolicyLevel,
    SessionId, Stage, StageContext, StageError, StageOutput, StagedPipeline,
};

struct NoEvents;

impl EventSink for NoEvents {
    fn emit(&self, _: CoreEvent) {}
}

struct Append;

impl Stage for Append {
    fn name(&self) -> &'static str {
        "append"
    }
    fn apply(&self, _: &StageContext, content: &str) -> Result<StageOutput, StageError> {
        Ok(StageOutput {
            content: format!("{content}|a"),
            applied: vec![AppliedOperation {
                stage: "append",
                operation: "append".to_string(),
            }],
        })
    }
}

struct Fail;

impl Stage for Fail {
    fn name(&self) -> &'static str {
        "fail"
    }
    fn apply(&self, _: &StageContext, _: &str) -> Result<StageOutput, StageError> {
        Err(StageError::new("injected failure"))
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

fn pipeline(stages: Vec<Box<dyn Stage>>) -> StagedPipeline {
    StagedPipeline::new(
        PolicyResolver::fixed(PolicyLevel::Balanced),
        stages,
        Box::new(NoEvents),
    )
}

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs `f` with a subscriber that captures log lines at `level` and above.
/// Captures run one at a time and rebuild the interest cache under their
/// own subscriber.
fn capture_logs(level: tracing::Level, f: impl FnOnce()) -> String {
    static CAPTURE: Mutex<()> = Mutex::new(());
    let _serial = CAPTURE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let buf = Buf::default();
    let writer = buf.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        tracing::callsite::rebuild_interest_cache();
        f()
    });
    String::from_utf8(buf.0.lock().unwrap().clone()).unwrap()
}

#[test]
fn stage_error_logs_a_warning_with_item_stage_and_reason() {
    let p = pipeline(vec![Box::new(Fail)]);

    // At WARN the optimize span is disabled, so the event itself must carry
    // the identifiers.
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
    let secret = "API_KEY=sk-test-not-a-real-key";
    let ok = pipeline(vec![Box::new(Append)]);
    let failing = pipeline(vec![Box::new(Append), Box::new(Fail)]);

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

/// Drops every line, including protected ones.
struct DropAll;

impl Stage for DropAll {
    fn name(&self) -> &'static str {
        "drop-all"
    }
    fn apply(&self, _: &StageContext, _: &str) -> Result<StageOutput, StageError> {
        Ok(StageOutput::unchanged(""))
    }
}

#[test]
fn discarded_stage_logs_a_warning_without_content() {
    let p = pipeline(vec![Box::new(DropAll)]);

    let logs = capture_logs(tracing::Level::WARN, || {
        p.optimize(item("error: boom"));
    });

    let warn = logs
        .lines()
        .find(|l| l.contains("WARN"))
        .unwrap_or_else(|| {
            panic!(
                "no warning in:
{logs}"
            )
        });
    assert!(warn.contains("drop-all"), "{warn}");
    assert!(warn.contains("item-1"), "{warn}");
    assert!(
        !logs.contains("boom"),
        "content leaked:
{logs}"
    );
}
