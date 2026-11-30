# Subsystem 7 — Policy Engine

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors, users configuring optimization  ·  **Roadmap phase(s):** Phase 2 — Optimization Engine  ·  **Up:** [Architecture overview](../overview.md)

---

## Purpose

The Policy Engine controls the level of optimization and lets users define exclusions and protected information (README "Policy Engine"). It turns configuration into a resolved policy that every transforming stage must obey. It implements the "Policy Driven" principle: users control optimization behavior and safety levels.

## Responsibilities

From README:

- Control the level of optimization.
- Allow users to define exclusions and protected information.

| Level | Behavior (README, verbatim) |
|---|---|
| **Safe** | Only remove clearly redundant information. |
| **Balanced** | Apply controlled filtering and output reduction. |
| **Advanced** | Apply more aggressive context optimization under user-defined policies. |

## Position in Pipeline

Stage 3, **Policy Resolve**, before any transforming stage. During this stage it also runs the [Rule Engine](rule-engine.md)'s protection rules on the original text. Its output (`ResolvedPolicy`, including all protected spans) is passed to Dedup, Rule/Output Filtering, and Context Prioritization.

## Inputs & Outputs (Proposed)

- **Inputs:** `[policy]`, `[policy.exclusions]`, `[rules]`, `[adapters.<name>].policy_level`, and item metadata (path, command, content kind).
- **Output:** `ResolvedPolicy { level, enabled_rules, exclusion_match, protected_spans }`.

## Behavior by Policy Level

**Proposed** mapping of rule categories ([Rule Engine](rule-engine.md)) and engine operations to levels. A check mark means enabled by default at that level.

| Operation | Safe | Balanced | Advanced |
|---|---|---|---|
| Exact duplicate removal ([Dedup](deduplication-engine.md)) | ✓ | ✓ | ✓ |
| `collapse-repeated-lines` (identical consecutive lines) | ✓ | ✓ | ✓ |
| Normalized duplicate detection | — | ✓ | ✓ |
| `collapse-duplicate-diagnostics` | — | ✓ | ✓ |
| `limit-output-length` (with head/tail and an elision marker) | — | ✓ | ✓ |
| Session-scope deduplication | — | — | ✓ |
| Context prioritization beyond protection ([Context Engine](context-engine.md)) | — | — | ✓ (user-defined policies) |
| `preserve-errors-and-paths` | always | always | always |
| `preserve-test-failures` | always | always | always |

**What `Advanced` is not:** it does **not** delete or rewrite an agent's conversation history, it does **not** call an LLM or any external service, and it does **not** override exclusions or protections. It only enables more aggressive *deterministic* reduction of content passing through LimitMeNoi, under policies the user defines. README non-goal: LimitMeNoi is not "a service that blindly deletes conversation history."

The default level is **`Safe`**.

## Exclusions & Protected Information

| Mechanism | Effect | Example |
|---|---|---|
| Path exclusion (`paths`) | Content associated with a matching path passes through unchanged | `secrets/**`, `*.lock` |
| Command exclusion (`commands`) | Output of matching commands passes through unchanged | a project's own diagnostic script |
| Content-kind exclusion (`content_kinds`) | All items of that kind pass through | `FileContent` |
| Protected pattern (`protected_patterns`) | Matching spans are never removed or altered, at any level | a project-specific error-code format |

Precedence: **exclusion > protection > level**. An excluded item skips every transforming stage. A protected span survives every rule.

## Implementation (Phase 2)

`limitmenoi-core` module `policy` implements resolution: `PolicyResolver::new(&Config)` compiles the policy (and is what configuration validation runs, so a valid configuration always resolves), and `resolve(&ContentItem)` returns a `ResolvedPolicy { level, rules, excluded, protected }`. The level is `adapters.<name>.policy_level` for the adapter named by the session ID's prefix before the first `:`, else `policy.level`. The enabled filtering rules are the level's defaults (table above), plus `rules.enabled`, minus `rules.disabled`. Items carry an optional `source` (command, path) that adapters fill in (Phase 3); exclusions by path or command apply only when it is known. Exclusion globs are matched leniently, because a missed exclusion would modify content the user asked to leave alone. A path glob: `**` crosses directories (`**/` may also match nothing), `*` and `?` do not, and wildcards match newlines; `\` is a separator in both pattern and path; case is ignored (Unicode simple case folding); the pattern may match the whole path or any part of it starting after a `/` (or a drive's `:`), and a match also covers everything below it, so `secrets`, `secrets/` and `secrets/**` all match `/home/u/proj/secrets/key`. A path is checked both as given and with `.`, `..` and repeated separators collapsed; symlinks are not resolved, and these forms are not normalised either, so a pattern may miss them: Windows segments with a trailing dot or space, 8.3 short names, NTFS stream suffixes (`::$DATA`), Unicode normalisation differences (NFC/NFD), and URL-encoded paths. An empty path pattern (or one that is only separators) is rejected at validation. A command glob matches the whole trimmed command, with `*` matching any characters, newlines included. If the policy cannot be built at runtime (a validated configuration always builds), every item passes through unchanged (`PolicyUnavailable`) rather than losing its exclusions. An excluded item skips protection work, since no stage sees it. Protected lines come from the protection rules of the [Rule Engine](rule-engine.md) and `protected_patterns`, each applied to one line at a time.

## Preservation Invariants

1. Exclusions and protections override every level, including `Advanced`.
2. Preservation rules cannot be disabled by configuration (validation rejects it — see [configuration.md](../configuration.md#validation)).
3. Merging configuration sources unions exclusions and protections. It never removes them.
4. Policy resolution is deterministic and has no side effects.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub struct ResolvedPolicy {
    pub level: PolicyLevel,
    pub enabled_rules: Vec<RuleId>,
    pub excluded: Option<ExclusionReason>,
    pub protected_spans: Vec<Span>,
}

pub trait PolicyEngine {
    fn resolve(&self, item: &ContentItem, adapter: &str) -> ResolvedPolicy;
}
```

## Crate & Module Location

`limitmenoi-core/src/policy/`.

## Configuration

`[policy]`, `[policy.exclusions]`, `[rules]`, `[adapters.<name>].policy_level` — see [configuration.md](../configuration.md#policy).

## Metrics Emitted

Resolved level per item, exclusion hits (by mechanism, without content), protected-span count.

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| Invalid protected regex | Rejected at config validation; service does not start or keep the old config |
| Resolution error at runtime | Item treated as excluded (passes through unchanged) |

## Testing Strategy

- Table-driven tests: each level × each rule category → enabled/disabled as in the table above.
- Exclusion precedence: an excluded item is unchanged at `Advanced`.
- Protection: a protected span survives every rule at every level.
- Config merge: a user file cannot drop a default protection.

## Roadmap Phase

Phase 2 — Optimization Engine: "Implement configurable optimization rules and policies."

## Open Questions

- Rule-to-level mapping above is Proposed and should be validated by Output Fidelity benchmarks ([metrics.md](../../benchmarks/metrics.md)).
- Thresholds: [OQ-14](../open-questions.md#oq-14).

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose, Responsibilities | [7. Policy Engine](../../../README.md#7-policy-engine), [Project Goals](../../../README.md#project-goals) (Policy Driven) |
| Behavior by Policy Level | [7. Policy Engine](../../../README.md#7-policy-engine) (level table) |
| What `Advanced` is not | [What LimitMeNoi Is Not](../../../README.md#what-limitmenoi-is-not), [Project Goals](../../../README.md#project-goals) (No Mandatory LLM) |
| Exclusions & Protected Information | [7. Policy Engine](../../../README.md#7-policy-engine) |
| Preservation Invariants | [Design Philosophy](../../../README.md#design-philosophy) #2 |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phase 2 |
