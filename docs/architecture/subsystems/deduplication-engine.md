# Subsystem 5 — Deduplication Engine

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors  ·  **Roadmap phase(s):** Phase 2 — Optimization Engine  ·  **Up:** [Architecture overview](../overview.md)

---

## Purpose

The Deduplication Engine identifies redundant information before it reaches an AI coding agent (README "Deduplication Engine"). It answers one question deterministically: *has this content, or an equivalent of it, already been delivered?*

## Responsibilities

From README, verbatim:

- Exact duplicate detection.
- Normalized content comparison.
- Hash-based identification.
- Repeated log and similar output detection.

README: "Semantic deduplication may be explored in later development stages." It is **out of scope** for this specification ([OQ-06](../open-questions.md#oq-06)).

## Position in Pipeline

Stage 5, **Dedup**, after Policy Resolve and before Rule/Output Filtering. The [Context Engine](context-engine.md) also calls it for context deduplication.

## Inputs & Outputs (Proposed)

- **Input:** a `ContentItem`, a `ResolvedPolicy`, and (for session scope) the session's fingerprint index.
- **Output:** the text with duplicate units replaced by back-reference markers, plus `DedupMatch` records.

## Methods

| Method | `DedupMatch` | How it works (Proposed) |
|---|---|---|
| Exact duplicate detection | `Exact` | Byte-identical units (lines, blocks, or whole items) are detected directly. |
| Normalized comparison | `Normalized` | Units are compared after normalization (below). Equal after normalization = duplicate. |
| Hash-based identification | `HashMatch` | A content fingerprint (a stable non-cryptographic hash of the normalized unit) indexes units seen in the session. On a hash hit, the units are **compared in full** before being treated as duplicates, so a hash collision can never remove distinct content. |
| Repeated log / similar output | `Normalized` or `HashMatch` | Log lines that differ only in volatile fields (timestamps, counters, durations, addresses) normalize to the same form. |

### Normalization steps (Proposed)

1. Strip ANSI escape codes and carriage-return redraws.
2. Collapse runs of whitespace; trim trailing whitespace.
3. Replace volatile tokens with placeholders: timestamps, durations, hex addresses, process/thread IDs.
4. *(Only when `dedup.normalize_paths = true`)* rewrite absolute paths relative to the project root.

Normalization is used **only for comparison**. The first occurrence is always delivered in its original, un-normalized form.

## Dedup Scope

*All content in this section is **Proposed**.*

| Scope | Meaning | Default level |
|---|---|---|
| `item` | Duplicates within a single content item | Safe and above |
| `session` | Content identical to something already delivered earlier in the same session | Advanced only |

## Behavior by Policy Level

*All content in this section is **Proposed**.*

| Level | Methods enabled |
|---|---|
| `Safe` | Exact, item scope. |
| `Balanced` | Exact + normalized + repeated-log detection, item scope. |
| `Advanced` | All methods, session scope (with back-references). |

## Preservation Invariants

1. **No silent loss:** a removed duplicate is replaced by a marker, for example `[duplicate of earlier output: <ref>]` or `[line repeated N times]`.
2. Protected spans are never deduplicated away. These are computed at Policy Resolve, before Dedup, and include the [Rule Engine](rule-engine.md)'s protection rules (errors, paths, test failures). Normalized matching never merges two units that contain distinct protected spans, so two error lines that differ only in an address or timestamp are both kept.
3. A hash match is always confirmed by full comparison.
4. Session-scope dedup only refers back to content TokenMeNoi itself delivered in that session. It never assumes what the agent still holds in its own history.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub enum DedupMatch { Exact, Normalized, HashMatch }

pub struct ContentFingerprint(u64);

pub trait Deduplicator {
    fn fingerprint(&self, unit: &str) -> ContentFingerprint;
    fn dedup(&self, item: &ContentItem, policy: &ResolvedPolicy, index: &mut SessionIndex)
        -> (String, Vec<(Span, DedupMatch)>);
}
```

## Crate & Module Location

`tokenmenoi-engine/src/dedup/`. The session fingerprint index is persisted through `tokenmenoi-storage` when session scope is enabled.

## Configuration

`[dedup]` — see [configuration.md](../configuration.md#dedup).

## Metrics Emitted

Duplicates found per method, bytes removed, markers inserted, index size per session.

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| Index unavailable | Falls back to item scope |
| Any error | Item continues to the next stage with its text unchanged |

## Testing Strategy

- Unit tests per method, including near-miss inputs that must **not** be treated as duplicates.
- A forced hash-collision test: distinct content with an equal fingerprint must not be removed.
- Normalization tests for each volatile-token class.
- Marker presence for every removal.

## Roadmap Phase

Phase 2 — Optimization Engine: "Implement output filtering and duplicate detection."

## Open Questions

- [OQ-06](../open-questions.md#oq-06) — semantic deduplication.
- Choice of hash function (stability across versions matters for persisted indexes) — decided in Phase 2.

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose, Responsibilities, Methods | [5. Deduplication Engine](../../../README.md#5-deduplication-engine) |
| Dedup Scope, Behavior by Policy Level | [7. Policy Engine](../../../README.md#7-policy-engine) |
| Preservation Invariants | [Design Philosophy](../../../README.md#design-philosophy) #2, [8. Session Manager](../../../README.md#8-session-manager) |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phase 2 |
