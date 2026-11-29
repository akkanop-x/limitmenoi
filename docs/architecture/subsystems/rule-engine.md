# Subsystem 6 — Rule Engine

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors  ·  **Roadmap phase(s):** Phase 2 — Optimization Engine  ·  **Up:** [Architecture overview](../overview.md)

---

## Purpose

The Rule Engine defines **deterministic** rules for how information is processed (README "Rule Engine"). It is the basis of "Optimization Without Dependency": every rule is a pure, explainable transformation that needs no model or external service.

## Responsibilities

From README, verbatim:

- Remove repeated lines and collapse duplicate diagnostic messages.
- Limit excessive command output.
- Preserve error messages and relevant file paths.
- Retain important test failure details.

## Position in Pipeline

The Rule Engine takes part in two stages:

- **Stage 3, Policy Resolve:** the [Policy Engine](policy-engine.md) runs the **protection rules** on the original text, before Dedup or any other transforming stage. The resulting protected spans go to every later stage.
- **Stage 6, Rule/Output Filtering:** the **filtering rules** run. The [Output Engine](output-engine.md) selects which rules apply to each content class, and the Rule Engine evaluates them under the `ResolvedPolicy`.

## Inputs & Outputs (Proposed)

- **Input:** a `ContentItem` (after dedup), a `ResolvedPolicy`, and protected spans.
- **Output:** a `RuleOutcome` per rule — the transformed text plus an `AppliedOperation` record (rule ID, lines/bytes affected, elision markers inserted).

## Rule Catalogue (Proposed IDs)

| Rule ID | Kind | README basis | Behavior |
|---|---|---|---|
| `collapse-repeated-lines` | filtering | "Remove repeated lines" | Consecutive identical lines become one line plus a marker such as `[repeated N times]`. |
| `collapse-duplicate-diagnostics` | filtering | "collapse duplicate diagnostic messages" | Identical diagnostics (same code, message, location pattern) become one entry plus a count and the list of distinct locations. |
| `limit-output-length` | filtering | "Limit excessive command output" | Over a configured threshold, keep head and tail and insert an explicit elision marker stating how much was omitted. The threshold is set after baseline measurement ([OQ-14](../open-questions.md#oq-14)). |
| `preserve-errors-and-paths` | protection | "Preserve error messages and relevant file paths" | Marks lines with error/warning severity, stack frames, and file paths with line numbers as protected spans. |
| `preserve-test-failures` | protection | "Retain important test failure details" | Marks failing test names, assertion messages, expected/actual values, and failure locations as protected. |

**Protection rules run first** — at Policy Resolve, on the original text, before Dedup — and produce protected spans. Filtering rules must leave protected spans byte-for-byte intact, and cannot remove the context lines that identify them (for example the test name heading a failure block).

## Behavior by Policy Level

Which filtering rules are enabled per level is defined in [Policy Engine — Behavior by Policy Level](policy-engine.md#behavior-by-policy-level). Protection rules run at every level and cannot be disabled.

## Preservation Invariants

1. **Determinism:** same input + same configuration → same output, byte for byte.
2. **Protected spans are never modified or removed.**
3. **No silent loss:** every removal leaves a visible marker in the output so the agent knows content was elided and can re-run or re-read the source.
4. **Order independence of protections:** protections are computed on the original text, before any filtering.
5. Rules never call an LLM or any network service.

## Implementation (Phase 2)

`limitmenoi-core` module `rules` holds the catalogue above (`RuleId`, with each rule's kind) and the rules enabled per level ([Policy Engine](policy-engine.md)). The protection rules are implemented line by line: a line is protected when `preserve-errors-and-paths` (severity markers such as `error` and `warning`, exception names, stack frames, and file paths with a line number) or `preserve-test-failures` (`FAILED`, `--- FAIL:`, Jest `●` headings, assertions, expected/actual and left/right values, pytest `E` lines) matches it, or when a user `protected_patterns` regex matches it. Also protected: `npm ERR!`, Go `FAIL <package>`, non-zero counts such as `2 errors` or `1 failed`, `Exception`, `command failed` / `build failed`, `Segmentation fault`, and a non-zero `exit status` or `exit code`. Lines are matched with ANSI colour codes stripped, and the protected line is the original text. A zero count such as `0 errors` or `0 failed` is not protected. The protected lines are the distinct ones in order of first occurrence. The pipeline enforces them after every stage (see [Core](core.md)): distinct protected lines must stay verbatim and in order, identical copies may merge into one, and any marker must go on its own line, never appended to a protected line. The filtering rules are implemented in Phase 2's next change.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub trait Rule {
    fn id(&self) -> &str;
    fn applies(&self, item: &ContentItem, level: PolicyLevel) -> bool;
    fn apply(&self, item: &ContentItem) -> RuleOutcome;
}

pub struct RuleOutcome {
    pub text: String,
    pub operation: Option<AppliedOperation>, // None = no change
    pub protected: Vec<PreservedSpan>,       // filled by protection rules
}
```

Custom rules from users or extensions implement the same trait (README "Extensible").

## Crate & Module Location

`limitmenoi-core/src/rules/` (rule definitions and evaluation). Content-class wiring is in `limitmenoi-engine/src/output/`.

## Configuration

`[rules]` — see [configuration.md](../configuration.md#rules).

## Metrics Emitted

Per rule: invocation count, lines/bytes removed, markers inserted, evaluation latency.

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| A rule errors | That rule's change is discarded; the item continues with the previous text; the error is logged |
| A rule would modify a protected span | The change is rejected (treated as a rule bug) and logged |

## Testing Strategy

- Golden-file tests per rule: input → expected output, at each policy level.
- Property tests: protected spans present in the input are present in the output; running a rule twice equals running it once (idempotence).
- Fixtures cover real-world-shaped compiler errors, stack traces, and test-runner output (synthetic or scrubbed).

## Roadmap Phase

Phase 2 — Optimization Engine: "Implement output filtering and duplicate detection" and "Implement configurable optimization rules and policies."

## Open Questions

- [OQ-14](../open-questions.md#oq-14) — `limit-output-length` threshold.
- Marker format exposed to agents (stable string vs structured metadata) — decided with the [adapter interface](../../integrations/adapter-interface.md) in Phase 3.

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose, Responsibilities, Rule Catalogue | [6. Rule Engine](../../../README.md#6-rule-engine) |
| Preservation Invariants | [Design Philosophy](../../../README.md#design-philosophy) #1, #2 |
| Proposed Interface | [Project Goals](../../../README.md#project-goals) (Extensible) |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phase 2 |
