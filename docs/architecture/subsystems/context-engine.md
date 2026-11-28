# Subsystem 2 — Context Engine

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors  ·  **Roadmap phase(s):** Phase 4 — Context Intelligence  ·  **Up:** [Architecture overview](../overview.md)

---

## Purpose

The Context Engine manages contextual information associated with coding sessions. **It prioritizes correctness over aggressive reduction** (README "Context Engine"). That sentence is its governing rule: when in doubt, it keeps the content.

## Responsibilities

From README, verbatim:

- Context inspection and prioritization.
- Relevance-based filtering.
- Context deduplication.
- Context handoff preparation.
- Preservation of important technical information.

## Position in Pipeline

Stage 7, **Context Prioritization**, after Rule/Output Filtering and before the optimized token estimate. It also serves session-level requests (context snapshots and handoff) through the [Session Manager](session-manager.md).

## Scope Boundary

The Context Engine works only on content **given to LimitMeNoi** by an adapter: tool outputs, and context snapshots an agent integration chooses to share (`ContentKind::Context`). It does not read, own, or modify the agent's internal conversation history ([Session Manager](session-manager.md) boundary).

## Inputs & Outputs (Proposed)

- **Inputs:** a `ContentItem` (or a context snapshot), the `ResolvedPolicy`, and session metadata (recent paths, recent errors, active task markers supplied by the adapter).
- **Outputs:** prioritized content, plus a `ContextAnnotation` that lists which spans are high-priority and why. For handoff: a `HandoffPackage` (see [Session Manager](session-manager.md)).

## Capabilities

### Context inspection and prioritization

**Proposed** deterministic signals for priority, highest first:

1. Protected spans (policy protections, errors, file paths, test failures).
2. Content referencing files or symbols that appear in recent errors in the same session.
3. Content referencing recently touched paths reported by the adapter.
4. Everything else.

### Relevance-based filtering

Phase 4 starts with the deterministic signals above. Lower-priority content may be shortened only at `Advanced` and only under user-defined policies. More sophisticated relevance analysis is an open research item ([OQ-12](../open-questions.md#oq-12)) and may not introduce a mandatory LLM.

### Context deduplication

Delegated to the [Deduplication Engine](deduplication-engine.md) and applied to context snapshots, with the scope the policy level allows: item scope (within one snapshot) at `Balanced`, session scope only at `Advanced`.

### Context handoff preparation

Builds a compact, factual summary of LimitMeNoi's own session metadata: open errors, key paths, test status, and optimization history. A user or agent can use it when continuing work in a new session. It is metadata assembled deterministically, **not** an LLM-written summary, and it never replaces the agent's history.

### Preservation of important technical information

Every protected span from the [Policy Engine](policy-engine.md) and [Rule Engine](rule-engine.md) is retained through this stage.

## Behavior by Policy Level

*All content in this section is **Proposed**.*

| Level | Context Engine behavior |
|---|---|
| `Safe` | Annotates priorities only; removes nothing. |
| `Balanced` | Annotates priorities; deduplicates exact repeats within one snapshot (item scope). |
| `Advanced` | Adds session-scope context deduplication; may shorten low-priority content under user-defined policies, with markers. |

## Preservation Invariants

1. Correctness over reduction: when priority is uncertain, content is kept.
2. Protected spans are never removed.
3. Every shortening leaves a marker.
4. The agent's internal conversation history is never read or modified unless the agent explicitly hands content to LimitMeNoi, and even then LimitMeNoi only returns an optimized copy.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub struct ContextAnnotation {
    pub high_priority: Vec<(Span, PriorityReason)>,
}

pub trait ContextEngine {
    fn prioritize(&self, item: &ContentItem, policy: &ResolvedPolicy, session: &SessionRecord)
        -> (String, ContextAnnotation);
    fn prepare_handoff(&self, session: &SessionRecord) -> HandoffPackage;
}
```

## Crate & Module Location

`limitmenoi-core/src/context/`.

## Configuration

`[policy]` (level and protections), `[session]` (handoff metadata) — see [configuration.md](../configuration.md#policy).

## Metrics Emitted

Items prioritized, spans marked high-priority, content shortened (bytes, with estimated tokens labelled as estimates), handoff packages produced.

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| Missing session metadata | Priority falls back to protections only; nothing removed |
| Any error | Content continues unchanged |

## Testing Strategy

- Safe and Balanced levels never shorten non-duplicate content (assert output ⊇ input lines).
- Protected spans survive at Advanced.
- Handoff package contains every open error from the session fixture.
- Deterministic prioritization for identical session state.

## Roadmap Phase

Phase 4 — Context Intelligence: "Implement context prioritization and protection", "Explore context relevance analysis", "Implement context handoff", "Evaluate adaptive optimization strategies".

## Open Questions

- [OQ-12](../open-questions.md#oq-12) — relevance analysis without a mandatory LLM.
- [OQ-06](../open-questions.md#oq-06) — semantic deduplication of context.
- Which session signals each agent can provide — depends on [OQ-07](../open-questions.md#oq-07), [OQ-08](../open-questions.md#oq-08), [OQ-09](../open-questions.md#oq-09).

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose, Responsibilities, Capabilities | [2. Context Engine](../../../README.md#2-context-engine) |
| Scope Boundary, Preservation Invariants | [8. Session Manager](../../../README.md#8-session-manager), [What LimitMeNoi Is Not](../../../README.md#what-limitmenoi-is-not) |
| Relevance-based filtering | [Project Goals](../../../README.md#project-goals) (No Mandatory LLM), [Development Roadmap](../../../README.md#development-roadmap) Phase 4 |
| Behavior by Policy Level | [7. Policy Engine](../../../README.md#7-policy-engine) |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phase 4 |
