# Subsystem 9 — Analytics Engine

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors, users reading optimization reports  ·  **Roadmap phase(s):** Phase 5 — Analytics and Release  ·  **Up:** [Architecture overview](../overview.md)

---

## Purpose

The Analytics Engine provides visibility into optimization performance (README "Analytics Engine"). It addresses the README problem of **Limited Visibility** — developers do not know where token consumption originates — and supports the "Measurable" and "Transparent Measurements" principles.

## Responsibilities

From README, verbatim:

- Original vs. optimized content size.
- Estimated tokens before and after optimization.
- Reduction ratio.
- Processing latency and optimization operation counts.

## Position in Pipeline

Stage 9, **Analytics Record**. It consumes `CoreEvent`s and `OptimizationEvent`s from the [Core](core.md) and stores aggregates locally.

## Inputs & Outputs (Proposed)

- **Input:** `OptimizationEvent` per item.
- **Outputs:** local SQLite aggregates, CLI reports, and a read-only local API endpoint (see [communication-protocol.md](../../integrations/communication-protocol.md)).

## Metrics

*All content in this section is **Proposed**.*

| Metric | Field(s) | Definition |
|---|---|---|
| Original vs optimized size | `original_bytes`, `optimized_bytes` | Byte length of content before and after the pipeline |
| Estimated tokens before/after | `est_tokens_before`, `est_tokens_after`, `est_strategy` | From the [Token Estimator](token-estimator.md). Always labelled as estimates. |
| Reduction ratio | `est_reduction_ratio` | `1 − est_tokens_after / est_tokens_before` (a fraction; undefined when `est_tokens_before = 0`). Also reported for bytes as `byte_reduction_ratio`. |
| Processing latency | `latency` (total and per stage) | Wall time inside the pipeline for one item |
| Operation counts | `operations` | Count of applied operations by rule ID / dedup method |
| Pass-through count | `passed_through` | Items returned unchanged, by reason (excluded, error, timeout, too large) |

**Provider-reported tokens** are not computed by LimitMeNoi. If an adapter supplies them, they are stored in separate `provider_*` fields and shown in a separate column, never merged with `est_*` values ([Token Estimator](token-estimator.md#estimated-vs-provider-reported-tokens)).

Aggregation dimensions (Proposed): session, adapter/agent, content kind, policy level, rule, time window.

## Privacy Rules

- Analytics stores **numbers and identifiers only**. It never stores content bodies.
- Items flagged sensitive are excluded from analytics by default (`analytics.exclude_sensitive = true`). Only a count of excluded items is kept.
- Command lines and paths are **not stored by default**. Records identify an item by kind, adapter, and session only. Setting `analytics.store_command_metadata = true` (Proposed) stores the command name and path, after the [sensitive-output detectors](../security-and-privacy.md#sensitive-output-handling) have run. Arguments are never stored.
- Data stays local. There is no telemetry upload.

## Reports (Proposed)

- `limitmenoi report` — summary per session or time window: items, bytes, estimated tokens before/after, reduction ratio, latency distribution, top rules by effect.
- `limitmenoi report --format json` — machine-readable output.
- Every report shows the estimation strategy and a line stating that token figures are estimates.

## Behavior by Policy Level

Analytics records the level of each item. It does not change behavior by level.

## Preservation Invariants

1. Estimated and provider-reported tokens are never combined.
2. No content bodies in analytics storage.
3. Sensitive items are excluded by default.
4. Analytics failure never affects optimization.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub struct OptimizationEvent {
    pub session_id: SessionId,
    pub item_kind: ContentKind,
    pub policy_level: PolicyLevel,
    pub original_bytes: u64,
    pub optimized_bytes: u64,
    pub est_tokens_before: Option<u64>,
    pub est_tokens_after: Option<u64>,
    pub est_strategy: EstimationStrategy,
    pub latency: Duration,
    pub operations: Vec<AppliedOperation>,
    pub sensitive: bool,
}

pub trait AnalyticsEngine {
    fn record(&self, event: &OptimizationEvent);
    fn report(&self, query: ReportQuery) -> Report;
}
```

## Crate & Module Location

`limitmenoi-core`, module `analytics/` ([OQ-03](../open-questions.md#oq-03)): event aggregation and report building, with no I/O. Aggregates are persisted by `limitmenoi-storage`. `limitmenoi-runtime` subscribes to the event channel and passes events to this module.

## Configuration

`[analytics]` — see [configuration.md](../configuration.md#analytics).

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| Storage write fails | Event dropped and counted in an in-memory error counter; optimization unaffected |
| Missing estimate | Recorded as missing (null), never as zero |

## Testing Strategy

- Reduction ratio formula, including the `est_tokens_before = 0` case.
- Sensitive items do not appear in stored records or reports.
- No content body appears in the analytics database (scan the test database for fixture strings).
- Reports label estimates and strategy.

## Roadmap Phase

Phase 5 — Analytics and Release: "Implement token usage analytics and optimization reports."

## Open Questions

None open. Resolved decisions this document depends on: [OQ-03](../open-questions.md#oq-03) (crate home), [OQ-11](../open-questions.md#oq-11) (analytics retention `"30d"`).

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose, Responsibilities, Metrics | [9. Analytics Engine](../../../README.md#9-analytics-engine), [The Problem](../../../README.md#the-problem) |
| Provider-reported tokens | [4. Token Estimator](../../../README.md#4-token-estimator), [Benchmarking Principles](../../../README.md#benchmarking-principles) #3 |
| Privacy Rules | [Security and Privacy](../../../README.md#security-and-privacy) |
| Crate & Module Location | [Repository Structure](../../../README.md#repository-structure) |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phase 5 |
