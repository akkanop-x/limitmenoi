# Subsystem 1 — TokenMeNoi Core

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors  ·  **Roadmap phase(s):** Phase 1 — Foundation  ·  **Up:** [Architecture overview](../overview.md)

---

## Purpose

The Core coordinates optimization operations, manages policies, and processes incoming data (README "TokenMeNoi Core"). It is the orchestrator: it owns the order of the pipeline and the guarantees around it (determinism, fail-open, event emission). The individual algorithms live in the other subsystems.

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

1. **Fail-open:** if any stage returns an error, panics (caught at the task boundary), or exceeds `service.optimization_timeout`, the Core returns the **original content unchanged** and records a pass-through event.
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

pub trait Pipeline {
    /// Never returns an error to the caller: failures produce a pass-through result.
    async fn optimize(&self, item: ContentItem) -> OptimizationResult;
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

The Core publishes `CoreEvent`s on an in-process channel (Tokio broadcast). Subscribers include the Analytics Engine (metrics), the Session Manager (optimization history), and Tracing (diagnostics). Events carry identifiers and metrics, **never content bodies**, so sensitive output does not leak through the event bus.

## Service Lifecycle (Phase 1)

README Phase 1: "Implement background service lifecycle". **Proposed** states:

```mermaid
stateDiagram-v2
    [*] --> Starting: tokenmenoi start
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

## Logging & Error Handling (Phase 1)

README Phase 1: "Establish logging and error handling".

- Structured logging with **Tracing**. Spans per request carry `session_id`, `item_id`, `adapter`, and stage name.
- Content bodies are never logged at any level. Sensitive output is redacted by default (`logging.redact_sensitive = true`).
- Errors are typed per crate. Every error crossing the pipeline boundary becomes a pass-through result plus a `warn`-level log, never a failure visible to the agent.

## Crate & Module Location

`tokenmenoi-core` (`lib.rs`). Pipeline step implementations relate to `tokenmenoi-engine/src/optimizer/` — the boundary is open ([OQ-04](../open-questions.md#oq-04)). Service lifecycle lives in `tokenmenoi-runtime`. See [workspace-and-crates.md](../workspace-and-crates.md).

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

- Unit: stage ordering, protections passed to every stage, determinism (run twice, compare).
- Fault injection: a stage that errors, panics, or sleeps past the timeout → original content returned.
- Integration (`tests/`): full pipeline over fixture inputs at each policy level.
- See [AGENTS.md](../../../AGENTS.md) §3.4.

## Roadmap Phase

Phase 1 — Foundation: workspace, configuration, service lifecycle, logging and error handling. Pipeline orchestration is exercised fully in Phase 2.

## Open Questions

- [OQ-04](../open-questions.md#oq-04) — Core vs `optimizer/` ownership.
- [OQ-14](../open-questions.md#oq-14) — optimization timeout and input-size defaults.

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose, Responsibilities | [1. TokenMeNoi Core](../../../README.md#1-tokenmenoi-core) |
| Position in Pipeline | [Architecture](../../../README.md#architecture) |
| Preservation Invariants | [Design Philosophy](../../../README.md#design-philosophy) #2, [What TokenMeNoi Is Not](../../../README.md#what-tokenmenoi-is-not) |
| Internal Event Management | [1. TokenMeNoi Core](../../../README.md#1-tokenmenoi-core) ("Internal event management") |
| Service Lifecycle, Logging & Error Handling | [Development Roadmap](../../../README.md#development-roadmap) Phase 1, [Technology Stack](../../../README.md#technology-stack) (Tokio, Tracing) |
| Configuration | [Technology Stack](../../../README.md#technology-stack) (TOML) |
| Testing Strategy | [Design Philosophy](../../../README.md#design-philosophy) #6 |
