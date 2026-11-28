# Subsystem 4 — Token Estimator

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors, benchmark contributors  ·  **Roadmap phase(s):** Phase 2 — Optimization Engine  ·  **Up:** [Architecture overview](../overview.md)

---

## Estimated vs Provider-Reported Tokens

README: "Token estimates are clearly distinguished from actual provider-reported usage." This distinction governs everything in this document.

| | Estimated tokens | Provider-reported tokens |
|---|---|---|
| **Source** | Computed locally by the Token Estimator | Reported by the model provider in its usage data |
| **Available to LimitMeNoi** | Always (computed locally) | Only if an agent integration exposes it. LimitMeNoi never calls a provider API to obtain it. |
| **Accuracy** | Approximate; depends on the tokenization strategy | Authoritative for billing |
| **Covers** | Only the content that passes through LimitMeNoi | Everything the agent sent to and received from the model |
| **Labelling** | Always `est_*` fields, with `is_estimate = true` and the strategy used | `provider_*` fields with the provider/model name |
| **Combined?** | **Never** summed, averaged, or presented as the same figure | **Never** |

Any report, API response, or benchmark that shows tokens states which kind it is.

## Purpose

The Token Estimator provides an approximate measurement of token consumption (README "Token Estimator"). It makes optimization **measurable** (Project Goals) without any network or LLM call.

## Responsibilities

From README, verbatim:

- Estimate input and output token usage.
- Compare optimized and original content.
- Track token consumption by session.
- Support model-specific tokenization strategies.

## Position in Pipeline

Stages 4 and 8: **Token Estimate (original)** and **Token Estimate (optimized)**. Both use the same strategy for one item, so the comparison is like-for-like (Benchmarking Principle #1).

## Inputs & Outputs (Proposed)

- **Input:** text, plus the configured strategy and model identifier.
- **Output:** a `TokenEstimate { count, strategy, is_estimate: true }`.
- **Comparison output:** `{ est_tokens_before, est_tokens_after, strategy }` attached to the `OptimizationResult` and emitted to [Analytics](analytics-engine.md).

## Estimation Strategies (Proposed)

| Strategy | When used | Notes |
|---|---|---|
| `ModelTokenizer(name)` | A local, model-compatible tokenizer is available for the configured model | README Benchmarking Principle #2: "Use model-compatible tokenizers where available." Availability: [OQ-05](../open-questions.md#oq-05). |
| `Heuristic` | No compatible tokenizer, or `estimator.strategy = "heuristic"` | Character/word-based approximation. Always labelled `Heuristic` so readers know its lower fidelity. |

`estimator.strategy = "auto"` selects `ModelTokenizer` when one is available for the configured model and otherwise `Heuristic`.

## Behavior by Policy Level

None. Estimation is measurement only and never changes content. It runs identically at every level.

## Preservation Invariants

1. The estimator never modifies content.
2. Every estimate carries its strategy and `is_estimate = true`.
3. Before/after comparisons for one item always use the same strategy.
4. No network or LLM calls.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub enum EstimationStrategy { ModelTokenizer(String), Heuristic }

pub struct TokenEstimate {
    pub count: u64,
    pub strategy: EstimationStrategy,
    pub is_estimate: bool, // always true
}

pub trait TokenEstimator {
    fn estimate(&self, text: &str) -> TokenEstimate;
    fn strategy(&self) -> EstimationStrategy;
}
```

## Session Tracking

Per session, the estimator's results are accumulated by the [Session Manager](session-manager.md) and [Analytics Engine](analytics-engine.md) as `est_tokens_before_total` and `est_tokens_after_total`, grouped by strategy. Totals from different strategies are not added together.

## Crate & Module Location

`limitmenoi-engine/src/estimator/`.

## Configuration

`[estimator]` — see [configuration.md](../configuration.md#estimator).

## Metrics Emitted

`est_tokens_before`, `est_tokens_after`, strategy, estimation latency.

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| Model tokenizer fails to load | Fall back to `Heuristic`, log a warning, label results accordingly |
| Estimation error | The item is still optimized and delivered. The estimate is recorded as missing, never as zero. |

## Testing Strategy

- Determinism: the same text yields the same estimate.
- Labelling: every estimate has `is_estimate = true` and a strategy.
- Consistency: before/after for one item use one strategy.
- When a model tokenizer is available, test it against known tokenization samples for that tokenizer.

## Roadmap Phase

Phase 2 — Optimization Engine: "Implement token estimation."

## Open Questions

- [OQ-05](../open-questions.md#oq-05) — tokenizer availability and fallback.
- Whether and how an adapter can supply provider-reported usage for side-by-side display — see [adapter-interface.md](../../integrations/adapter-interface.md).

## Traceability

| Section in this doc | README section |
|---|---|
| Estimated vs Provider-Reported Tokens | [4. Token Estimator](../../../README.md#4-token-estimator), [Benchmarking Principles](../../../README.md#benchmarking-principles) #3 |
| Purpose, Responsibilities | [4. Token Estimator](../../../README.md#4-token-estimator), [Project Goals](../../../README.md#project-goals) (Measurable) |
| Estimation Strategies | [Benchmarking Principles](../../../README.md#benchmarking-principles) #2 |
| Preservation Invariants | [Project Goals](../../../README.md#project-goals) (No Mandatory LLM) |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phase 2 |
