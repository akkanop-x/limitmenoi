use super::*;
use std::sync::mpsc;

use limitmenoi_core::{
    AppliedOperation, ContentKind, ItemId, Outcome, PolicyLevel, SessionId, Stage, StageContext,
    StageError, StageOutput,
};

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

/// Appends `|<policy>` so tests can see which pipeline ran.
struct Tag;

impl Stage for Tag {
    fn name(&self) -> &'static str {
        "tag"
    }
    fn apply(&self, ctx: &StageContext, content: &str) -> Result<StageOutput, StageError> {
        Ok(StageOutput {
            content: format!("{content}|{:?}", ctx.policy.level),
            applied: vec![AppliedOperation {
                stage: "tag",
                operation: "tag".to_string(),
            }],
        })
    }
}

struct Panics;

impl Stage for Panics {
    fn name(&self) -> &'static str {
        "panics"
    }
    fn apply(&self, _: &StageContext, _: &str) -> Result<StageOutput, StageError> {
        panic!("injected panic");
    }
}

/// Signals when it starts, then blocks until released (or the sender drops).
struct Blocks {
    entered: tokio::sync::mpsc::UnboundedSender<()>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl Stage for Blocks {
    fn name(&self) -> &'static str {
        "blocks"
    }
    fn apply(&self, _: &StageContext, content: &str) -> Result<StageOutput, StageError> {
        let _ = self.entered.send(());
        let _ = self.release.lock().unwrap().recv();
        Ok(StageOutput::unchanged(content))
    }
}

fn item(body: &str) -> ContentItem {
    ContentItem {
        id: ItemId::new("item-1"),
        session_id: SessionId::new("test:s1"),
        kind: ContentKind::TerminalOutput,
        body: body.to_string(),
        source: Default::default(),
    }
}

fn config(toml: &str) -> Config {
    Config::from_toml("test.toml", toml).unwrap()
}

fn start_with(
    toml: &str,
    stage: impl Fn() -> Box<dyn Stage> + Send + Sync + 'static,
) -> (Service, Recorder) {
    let rec = Recorder::default();
    let service = Service::start(
        config(toml),
        move |cfg, events| StagedPipeline::new(policy_resolver(cfg), vec![stage()], events),
        Arc::new(rec.clone()),
    );
    (service, rec)
}

/// A blocking stage plus the handles to observe and release it.
fn blocking() -> (
    impl Fn() -> Box<dyn Stage> + Send + Sync + 'static,
    tokio::sync::mpsc::UnboundedReceiver<()>,
    mpsc::Sender<()>,
) {
    let (entered_tx, entered_rx) = tokio::sync::mpsc::unbounded_channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Arc::new(Mutex::new(Some(release_rx)));
    let make = move || -> Box<dyn Stage> {
        let rx = release_rx
            .lock()
            .unwrap()
            .take()
            .unwrap_or_else(|| mpsc::channel().1);
        Box::new(Blocks {
            entered: entered_tx.clone(),
            release: Mutex::new(rx),
        })
    };
    (make, entered_rx, release_tx)
}

fn passed_through(r: &OptimizationResult, reason: PassThroughReason, body: &str) {
    assert_eq!(r.optimized, body);
    assert_eq!(r.original, body);
    assert!(r.applied.is_empty());
    assert_eq!(r.outcome, Outcome::PassedThrough(reason));
}

#[tokio::test]
async fn start_is_ready_and_optimizes() {
    let (service, _) = start_with("[policy]\nlevel = \"balanced\"\n", || Box::new(Tag));

    assert_eq!(service.state(), ServiceState::Ready);
    let r = service.optimize(item("x")).await;
    assert_eq!(r.optimized, "x|Balanced");
    assert_eq!(r.outcome, Outcome::Optimized);
}

#[tokio::test]
async fn stage_panic_returns_original_content() {
    let (service, rec) = start_with("", || Box::new(Panics));

    let r = service.optimize(item("original")).await;

    passed_through(
        &r,
        PassThroughReason::StageError { stage: None },
        "original",
    );
    assert!(rec.events().contains(&CoreEvent::ItemPassedThrough {
        item: ItemId::new("item-1"),
        reason: PassThroughReason::StageError { stage: None },
    }));
    assert_eq!(
        service.state(),
        ServiceState::Ready,
        "a panic does not stop the service"
    );
}

#[tokio::test(start_paused = true)]
async fn timeout_returns_original_content() {
    let (make, mut entered, release) = blocking();
    let (service, rec) = start_with("[service]\noptimization_timeout = \"2s\"\n", make);

    let pending = tokio::spawn({
        let service = service.clone();
        async move { service.optimize(item("original")).await }
    });
    assert!(entered.recv().await.is_some(), "stage is running");
    // Tokio does not auto-advance a paused clock while a blocking task runs,
    // so move it past the timeout explicitly. No wall-clock dependence.
    tokio::time::advance(std::time::Duration::from_secs(3)).await;
    let r = pending.await.unwrap();

    passed_through(&r, PassThroughReason::Timeout, "original");
    assert!(rec.events().contains(&CoreEvent::ItemPassedThrough {
        item: ItemId::new("item-1"),
        reason: PassThroughReason::Timeout,
    }));
    drop(release);
}

#[tokio::test]
async fn oversize_input_passes_through_without_running_stages() {
    let (service, _) = start_with("[security]\nmax_input_bytes = 4\n", || Box::new(Tag));

    let r = service.optimize(item("12345")).await;
    passed_through(&r, PassThroughReason::InputTooLarge, "12345");

    let r = service.optimize(item("1234")).await;
    assert_eq!(r.outcome, Outcome::Optimized, "at the limit is allowed");
}

#[tokio::test]
async fn reload_applies_a_valid_configuration() {
    let (service, _) = start_with("", || Box::new(Tag));

    service
        .reload(Ok(config("[policy]\nlevel = \"advanced\"\n")))
        .unwrap();

    assert_eq!(service.state(), ServiceState::Ready);
    assert_eq!(service.config().policy.level, PolicyLevel::Advanced);
    assert_eq!(service.optimize(item("x")).await.optimized, "x|Advanced");
}

#[tokio::test]
async fn invalid_reload_keeps_the_previous_configuration() {
    let (service, _) = start_with("[policy]\nlevel = \"balanced\"\n", || Box::new(Tag));
    let invalid = Config::from_toml("bad.toml", "[policy]\nlevel = \"nope\"\n");

    let err = service.reload(invalid).unwrap_err();

    assert!(matches!(err, ReloadError::Invalid(_)), "{err}");
    assert_eq!(service.state(), ServiceState::Ready);
    assert_eq!(service.optimize(item("x")).await.optimized, "x|Balanced");
}

#[tokio::test]
async fn shutdown_waits_for_in_flight_items() {
    let (make, mut entered, release) = blocking();
    let (service, _) = start_with("", make);

    let in_flight = tokio::spawn({
        let service = service.clone();
        async move { service.optimize(item("busy")).await }
    });
    entered.recv().await.unwrap();

    let stopping = tokio::spawn({
        let service = service.clone();
        async move { service.shutdown().await }
    });
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(service.state(), ServiceState::Draining);
    assert!(
        !stopping.is_finished(),
        "shutdown must wait for the in-flight item"
    );

    release.send(()).unwrap();
    let r = in_flight.await.unwrap();
    stopping.await.unwrap();

    assert_eq!(r.outcome, Outcome::Optimized, "in-flight item completed");
    assert_eq!(service.state(), ServiceState::Stopped);
}

#[tokio::test]
async fn items_after_shutdown_pass_through() {
    let (service, rec) = start_with("", || Box::new(Tag));
    service.shutdown().await;

    let r = service.optimize(item("late")).await;

    passed_through(&r, PassThroughReason::ShuttingDown, "late");
    assert!(rec.events().contains(&CoreEvent::ItemPassedThrough {
        item: ItemId::new("item-1"),
        reason: PassThroughReason::ShuttingDown,
    }));
}

#[tokio::test]
async fn reload_after_shutdown_is_refused() {
    let (service, _) = start_with("", || Box::new(Tag));
    service.shutdown().await;

    let err = service.reload(Ok(Config::default())).unwrap_err();

    assert!(
        matches!(err, ReloadError::NotReady(ServiceState::Stopped)),
        "{err}"
    );
}

// --- cases raised by the ECC reviews of PR #7 ---

/// A stage that always fails, so the pipeline itself passes through.
struct Fails;

impl Stage for Fails {
    fn name(&self) -> &'static str {
        "fails"
    }
    fn apply(&self, _: &StageContext, _: &str) -> Result<StageOutput, StageError> {
        Err(StageError::new("injected"))
    }
}

fn outcomes(rec: &Recorder) -> Vec<CoreEvent> {
    rec.events()
        .into_iter()
        .filter(|e| !matches!(e, CoreEvent::ItemReceived { .. }))
        .collect()
}

#[tokio::test]
async fn each_item_gets_exactly_one_outcome_event() {
    let (service, rec) = start_with("", || Box::new(Tag));
    service.optimize(item("x")).await;
    assert_eq!(
        outcomes(&rec),
        [CoreEvent::ItemOptimized {
            item: ItemId::new("item-1")
        }]
    );

    let (service, rec) = start_with("", || Box::new(Fails));
    service.optimize(item("x")).await;
    assert_eq!(
        outcomes(&rec),
        [CoreEvent::ItemPassedThrough {
            item: ItemId::new("item-1"),
            reason: PassThroughReason::StageError {
                stage: Some("fails")
            },
        }]
    );
}

#[test]
fn pipeline_sink_forwards_progress_but_not_outcomes() {
    let rec = Recorder::default();
    let sink = PipelineSink(Arc::new(rec.clone()));
    let id = ItemId::new("late");

    sink.emit(CoreEvent::ItemReceived { item: id.clone() });
    sink.emit(CoreEvent::ItemOptimized { item: id.clone() });
    sink.emit(CoreEvent::ItemPassedThrough {
        item: id.clone(),
        reason: PassThroughReason::StageError { stage: None },
    });

    // A pipeline abandoned after a timeout may finish later; only the
    // service reports outcomes, so its late result can never contradict
    // the Timeout the agent received.
    assert_eq!(rec.events(), [CoreEvent::ItemReceived { item: id }]);
}

#[tokio::test]
async fn reload_restores_ready_when_the_builder_panics() {
    let rec = Recorder::default();
    let service = Service::start(
        config(""),
        |cfg, events| {
            assert!(cfg.policy.level != PolicyLevel::Advanced, "builder bug");
            StagedPipeline::new(policy_resolver(cfg), vec![Box::new(Tag)], events)
        },
        Arc::new(rec),
    );

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        service.reload(Ok(config("[policy]\nlevel = \"advanced\"\n")))
    }));

    assert!(panicked.is_err());
    assert_eq!(service.state(), ServiceState::Ready);
    service
        .reload(Ok(config("[policy]\nlevel = \"balanced\"\n")))
        .unwrap();
    assert_eq!(service.optimize(item("x")).await.optimized, "x|Balanced");
}

#[tokio::test]
async fn second_shutdown_keeps_the_service_stopped() {
    let (service, _) = start_with("", || Box::new(Tag));
    service.shutdown().await;

    // Hold the in-flight gate so a second shutdown that re-entered Draining
    // would be observable while it waits.
    let guard = service.inner.in_flight.read().await;
    let second = tokio::spawn({
        let service = service.clone();
        async move { service.shutdown().await }
    });
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(
        service.state(),
        ServiceState::Stopped,
        "not reset to Draining"
    );
    drop(guard);
    second.await.unwrap();

    assert_eq!(service.state(), ServiceState::Stopped);
}

#[tokio::test]
async fn every_item_outcome_is_recorded_once_in_its_session() {
    use crate::sessions::SessionRecorder;
    use limitmenoi_core::session::{ItemOutcome, RecordedOperation, SessionStore};
    use limitmenoi_storage::database::{DATABASE_FILE, Database};

    let dir = std::env::temp_dir()
        .join("limitmenoi-runtime-tests")
        .join(format!("service-sessions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(DATABASE_FILE);
    let recorder = SessionRecorder::start(Some(path.clone()), std::time::Duration::from_secs(3600));
    let service = Service::start_with_sessions(
        config("[security]\nmax_input_bytes = 8\n"),
        |cfg, events| StagedPipeline::new(policy_resolver(cfg), vec![Box::new(Tag)], events),
        Arc::new(Recorder::default()),
        recorder.sink(),
    );

    service.optimize(item("small")).await;
    service.optimize(item("much too large")).await;
    service.shutdown().await;
    service.optimize(item("late")).await;
    drop(service);
    drop(recorder);

    let items = Database::open(&path)
        .unwrap()
        .load_items(&SessionId::new("test:s1"))
        .unwrap();
    let outcomes: Vec<_> = items.iter().map(|i| i.outcome).collect();
    assert_eq!(
        outcomes,
        [
            ItemOutcome::Optimized,
            ItemOutcome::InputTooLarge,
            ItemOutcome::ShuttingDown
        ]
    );
    assert_eq!(items[0].original_bytes, 5);
    assert_eq!(items[0].optimized_bytes, "small|Safe".len() as u64);
    assert_eq!(
        items[0].operations,
        [RecordedOperation {
            stage: "tag".to_string(),
            operation: "tag".to_string(),
        }]
    );
    assert_eq!(items[1].original_bytes, items[1].optimized_bytes);
}

/// A service recording sessions to a fresh database, and that database.
fn start_recording(
    test: &str,
    toml: &str,
    stage: impl Fn() -> Box<dyn Stage> + Send + Sync + 'static,
) -> (
    Service,
    crate::sessions::SessionRecorder,
    std::path::PathBuf,
) {
    let dir = std::env::temp_dir()
        .join("limitmenoi-runtime-tests")
        .join(format!("{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(limitmenoi_storage::database::DATABASE_FILE);
    let recorder = crate::sessions::SessionRecorder::start(
        Some(path.clone()),
        std::time::Duration::from_secs(3600),
    );
    let service = Service::start_with_sessions(
        config(toml),
        move |cfg, events| StagedPipeline::new(policy_resolver(cfg), vec![stage()], events),
        Arc::new(Recorder::default()),
        recorder.sink(),
    );
    (service, recorder, path)
}

fn recorded_outcomes(path: &std::path::Path) -> Vec<limitmenoi_core::session::ItemOutcome> {
    use limitmenoi_core::session::SessionStore;
    limitmenoi_storage::database::Database::open(path)
        .unwrap()
        .load_items(&SessionId::new("test:s1"))
        .unwrap()
        .into_iter()
        .map(|i| i.outcome)
        .collect()
}

#[tokio::test]
async fn a_stage_panic_is_recorded_as_a_stage_error() {
    let (service, recorder, path) = start_recording("record-panic", "", || Box::new(Panics));

    service.optimize(item("original")).await;
    recorder.stop();

    assert_eq!(
        recorded_outcomes(&path),
        [limitmenoi_core::session::ItemOutcome::StageError]
    );
}

#[tokio::test(start_paused = true)]
async fn a_timeout_is_recorded_once_and_the_late_result_is_not() {
    let (make, mut entered, release) = blocking();
    let (service, recorder, path) = start_recording(
        "record-timeout",
        "[service]\noptimization_timeout = \"2s\"\n",
        make,
    );

    let pending = tokio::spawn({
        let service = service.clone();
        async move { service.optimize(item("original")).await }
    });
    assert!(entered.recv().await.is_some(), "stage is running");
    tokio::time::advance(std::time::Duration::from_secs(3)).await;
    pending.await.unwrap();
    // The abandoned pipeline finishes now; its result must not be recorded.
    drop(release);
    recorder.stop();

    assert_eq!(
        recorded_outcomes(&path),
        [limitmenoi_core::session::ItemOutcome::Timeout]
    );
}

#[tokio::test]
async fn excluded_items_are_recorded_as_excluded() {
    let (service, recorder, path) = start_recording(
        "record-excluded",
        "[policy.exclusions]\ncontent_kinds = [\"terminal_output\"]\n",
        || Box::new(Tag),
    );

    let r = service.optimize(item("error: boom")).await;
    recorder.stop();

    assert_eq!(r.optimized, "error: boom");
    assert_eq!(
        recorded_outcomes(&path),
        [limitmenoi_core::session::ItemOutcome::Excluded]
    );
}

#[test]
fn a_policy_that_cannot_be_built_passes_every_item_through() {
    let mut cfg = Config::default();
    cfg.policy.exclusions.protected_patterns = vec!["(".to_string()];

    let resolver = policy_resolver(&cfg);

    assert!(resolver.resolve(&item("x")).excluded.is_some());
}
