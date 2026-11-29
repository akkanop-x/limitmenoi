# Subsystem 1 — LimitMeNoi Core

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors  ·  **Roadmap phase(s):** Phase 1 — Foundation  ·  **Up:** [Architecture overview](../overview.md)

---

## Purpose

The Core coordinates optimization operations, manages policies, and processes incoming data (README "LimitMeNoi Core"). It is the orchestrator: it owns the order of the pipeline and the guarantees around it (determinism, fail-open, event emission). The individual algorithms live in the other subsystems.

## Responsibilities

From README, verbatim:

- Optimization pipeline execution.
- Context management.
- Rule evaluation.
- Session coordination.
- Policy enforcement.
- Internal event management.

## Position in Pipeline

The Core drives every canonical stage defined in the [overview](../overview.md#data-flow-proposed):

`Adapter Ingress → Session Resolve → Policy Resolve → Token Estimate (original) → Dedup → Rule/Output Filtering → Context Prioritization → Token Estimate (optimized) → Analytics Record → Adapter Egress`

It calls the [Session Manager](session-manager.md), [Policy Engine](policy-engine.md), [Token Estimator](token-estimator.md), [Deduplication Engine](deduplication-engine.md), [Rule Engine](rule-engine.md), [Output Engine](output-engine.md), [Context Engine](context-engine.md), and [Analytics Engine](analytics-engine.md) in that order.

## Inputs & Outputs (Proposed)

- **Input:** a `ContentItem` from the runtime (delivered by an adapter), plus the resolved configuration.
- **Output:** an `OptimizationResult` with the original content, the optimized content, the list of applied operations, and the preserved spans.

## Behavior by Policy Level

The Core does not change its own behavior by level. It passes the resolved `PolicyLevel` and exclusions to each stage. Stages that a level disables are skipped. See [Policy Engine](policy-engine.md#behavior-by-policy-level).

| Level | Core behavior |
|---|---|
| `Safe` | Runs all stages; stages apply only their Safe-level operations. |
| `Balanced` | Same orchestration; stages apply Balanced-level operations. |
| `Advanced` | Same orchestration; stages apply Advanced-level operations under user-defined policies. |

## Preservation Invariants

1. **Fail-open:** if any stage returns an error, panics, or exceeds `service.optimization_timeout`, the **original content is returned unchanged** and a pass-through event is recorded. `StagedPipeline` handles stage errors; `limitmenoi-runtime` handles timeouts and panics at the task boundary and builds the same pass-through result ([OQ-04](../open-questions.md#oq-04)).
2. **Protections first:** policy exclusions and protected spans are resolved before any transforming stage runs, and every stage receives them.
3. **Determinism:** for the same input, configuration, and session state, the pipeline produces the same output. No stage may depend on randomness or wall-clock time for its content decisions.
4. **No history ownership:** the Core never instructs an adapter to delete or rewrite an agent's conversation history.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub enum PolicyLevel { Safe, Balanced, Advanced }

pub enum ContentKind { TerminalOutput, BuildLog, TestResult, SearchResult, FileContent, Context }

pub struct ContentItem {
    pub id: ItemId,
    pub session_id: SessionId,
    pub kind: ContentKind,
    pub body: String,
    pub metadata: ItemMetadata, // command, path, exit code, adapter name, …
}

pub struct OptimizationResult {
    pub original: String,
    pub optimized: String,
    pub applied: Vec<AppliedOperation>,
    pub preserved: Vec<PreservedSpan>,
}

/// One pipeline stage. Implemented in `limitmenoi-engine/src/optimizer/` (OQ-04).
pub trait Stage: Send + Sync {
    fn name(&self) -> &'static str;
    fn apply(&self, ctx: &StageContext, content: StageInput) -> Result<StageOutput, StageError>;
}

/// Synchronous orchestrator owned by the Core. Runs stages in a fixed order.
pub struct StagedPipeline { stages: Vec<Box<dyn Stage>>, events: Box<dyn EventSink> }

impl StagedPipeline {
    /// Never returns an error to the caller: a stage error produces a pass-through result.
    pub fn optimize(&self, item: ContentItem) -> OptimizationResult;
}

/// Event output. The runtime implements it with a Tokio broadcast channel.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: CoreEvent);
}

pub enum CoreEvent {
    ItemReceived { item: ItemId },
    ItemOptimized { item: ItemId },
    ItemPassedThrough { item: ItemId, reason: PassThroughReason },
    SessionStarted { session: SessionId },
    SessionEnded { session: SessionId },
}
```

## Internal Event Management (Proposed)

The Core publishes `CoreEvent`s through the `EventSink` trait. `limitmenoi-runtime` implements it with an in-process Tokio broadcast channel, so `limitmenoi-core` itself does not depend on Tokio ([OQ-04](../open-questions.md#oq-04)). Subscribers include the Analytics Engine (metrics), the Session Manager (optimization history), and Tracing (diagnostics). Events carry identifiers and metrics, **never content bodies**, so sensitive output does not leak through the event bus.

## Service Lifecycle (Phase 1)

README Phase 1: "Implement background service lifecycle". **Proposed** states:

```mermaid
stateDiagram-v2
    [*] --> Starting: limitmenoi start
    Starting --> Ready: config valid, storage open, transports bound
    Starting --> Failed: invalid config / bind error
    Ready --> Reloading: config change
    Reloading --> Ready: new config valid
    Reloading --> Ready: new config invalid (keep old, log error)
    Ready --> Draining: shutdown signal
    Draining --> Stopped: in-flight items finished or timed out (fail-open)
    Stopped --> [*]
    Failed --> [*]
```

**Implemented in `limitmenoi-runtime` module `service`:** `Service::start` (Starting → Ready), `reload` (Ready → Reloading → Ready; an invalid configuration is logged and the old one kept), `shutdown` (Draining: new items pass through with reason `ShuttingDown`; waits for in-flight items → Stopped) and `optimize`, which runs the pipeline on a blocking thread and fails open on `service.optimization_timeout`, a panic, or `security.max_input_bytes`. A timed-out pipeline keeps running on its thread; its result is discarded. `Failed` is not a runtime state: an invalid configuration at startup makes `limitmenoi start` print the error and exit with a failure code. Reload is triggered by SIGHUP on Unix; Windows has no reload trigger yet. The log level and format are fixed at startup. Ctrl-C and, on Unix, SIGTERM start the drain. The service emits exactly one outcome event (`ItemOptimized` or `ItemPassedThrough`) per item, after it knows what the agent receives; pipelines it runs publish progress events only. A pipeline abandoned after a timeout therefore cannot report an optimization the agent never got, and the process exits without waiting for such threads. A panic hook logs only the panic location and withholds every panic message, because a message can quote content. **Follow-ups:** bound concurrent blocking work with `security.max_concurrent_requests` once [OQ-14](../open-questions.md#oq-14) sets a default (until then, repeated timeouts can occupy blocking threads, and with no `service.optimization_timeout` a hung stage delays shutdown); trim configuration parse errors to the line, column and key before [OQ-10](../open-questions.md#oq-10) adds a credential key (today a parse error echoes the offending line to the user's terminal). `limitmenoi start` runs in the foreground until Ctrl-C. `stop` and `status` need a channel to the running service and wait for the transports ([OQ-01](../open-questions.md#oq-01), Phase 3).

## Logging & Error Handling (Phase 1)

README Phase 1: "Establish logging and error handling".

- Structured logging with **Tracing**. Spans per request carry `session_id`, `item_id`, `adapter`, and stage name. Pass-through warnings repeat `item_id` and `session_id` as event fields, because the per-item span is disabled when `service.log_level` is `warn` or `error`.
- Content bodies are never logged at any level. Sensitive output is redacted by default (`logging.redact_sensitive = true`).
- Errors are typed per crate. Every error crossing the pipeline boundary becomes a pass-through result plus a `warn`-level log, never a failure visible to the agent. A `StageError` message is logged, so it must describe the failure without quoting content.
- `limitmenoi-runtime` module `logging` installs the subscriber (`service.log_level`, `logging.format`) and redacts every event and span field value with the [sensitive-output detector](../security-and-privacy.md#sensitive-output-handling) before it is escaped and written, when `logging.redact_sensitive = true`.

## Policy and Protection in the Pipeline (Phase 2)

`StagedPipeline::new` takes a `PolicyResolver` (see [Policy Engine](policy-engine.md)). For each item the pipeline resolves the policy before any stage runs. An excluded item passes through unchanged with the reason `Excluded` (recorded in its session as `excluded`), and no stage runs. Otherwise every stage receives the `ResolvedPolicy` in its `StageContext` (level, enabled rules, protected lines). After each stage the pipeline checks that every distinct protected line is still present as a whole line, verbatim and in its original order; if not, that stage's change is discarded (the item continues with the previous text), and a warning names the stage and item but never the content. A stage error still passes the whole item through, as before. The runtime builds the resolver with `limitmenoi_runtime::service::policy_resolver`, which never panics: if a configuration somehow does not build, it logs the error and falls back to the policy level with built-in protection only.

## Crate & Module Location

`limitmenoi-core` (`lib.rs`): the `Stage` and `EventSink` traits and `StagedPipeline`. Concrete stages live in `limitmenoi-engine/src/optimizer/`. Timeout, panic isolation, the event channel and the service lifecycle live in `limitmenoi-runtime` ([OQ-04](../open-questions.md#oq-04)). See [workspace-and-crates.md](../workspace-and-crates.md).

## Configuration

`[service]`, `[logging]` — see [configuration.md](../configuration.md#service).

## Metrics Emitted

Per item: total pipeline latency, per-stage latency, outcome (`optimized` / `passed_through` with reason), operation count. Consumed by the [Analytics Engine](analytics-engine.md).

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| Stage error or panic | Original content returned; `ItemPassedThrough { reason: StageError }` |
| Timeout | Original content returned; `ItemPassedThrough { reason: Timeout }` |
| Input exceeds `security.max_input_bytes` | Original content returned unprocessed; `reason: InputTooLarge` |
| Storage unavailable | Optimization continues; analytics/session writes are skipped and logged |
| Invalid config on reload | Previous configuration stays active |

## Testing Strategy

- Unit (`limitmenoi-core`, with test stages): stage ordering, protections passed to every stage, determinism (run twice, compare), a stage error → original content returned.
- Fault injection (`limitmenoi-runtime`): a stage that panics or exceeds the timeout → original content returned. Timeout tests run on Tokio's paused test clock, so they do not depend on wall-clock timing.
- Integration (`tests/`): full pipeline over fixture inputs at each policy level.
- See [AGENTS.md](../../../AGENTS.md) §3.4.

## Roadmap Phase

Phase 1 — Foundation: workspace, configuration, service lifecycle, logging and error handling. Pipeline orchestration is exercised fully in Phase 2.

## Open Questions

- [OQ-14](../open-questions.md#oq-14) — optimization timeout and input-size defaults.

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose, Responsibilities | [1. LimitMeNoi Core](../../../README.md#1-limitmenoi-core) |
| Position in Pipeline | [Architecture](../../../README.md#architecture) |
| Preservation Invariants | [Design Philosophy](../../../README.md#design-philosophy) #2, [What LimitMeNoi Is Not](../../../README.md#what-limitmenoi-is-not) |
| Internal Event Management | [1. LimitMeNoi Core](../../../README.md#1-limitmenoi-core) ("Internal event management") |
| Service Lifecycle, Logging & Error Handling | [Development Roadmap](../../../README.md#development-roadmap) Phase 1, [Technology Stack](../../../README.md#technology-stack) (Tokio, Tracing) |
| Configuration | [Technology Stack](../../../README.md#technology-stack) (TOML) |
| Testing Strategy | [Design Philosophy](../../../README.md#design-philosophy) #6 |
