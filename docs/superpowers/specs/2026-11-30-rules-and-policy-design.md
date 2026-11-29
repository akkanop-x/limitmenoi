# Design: Rules and Policy (Phase 2, project 1 of 4)

Date: 2026-11-30 · Roadmap: Phase 2 — "Implement configurable optimization rules and policies" · Specs: [policy-engine.md](../../architecture/subsystems/policy-engine.md), [rule-engine.md](../../architecture/subsystems/rule-engine.md), [configuration.md](../../architecture/configuration.md)

## Intent

Phase 2 makes LimitMeNoi actually reduce content. Before any stage is allowed to remove anything, the pipeline needs the safety layer the specs require: a per-item policy (level, enabled rules, exclusions) and **protection** of error messages, file paths, test-failure details and user-protected patterns, enforced so that no stage can lose them. This project builds that layer. The reducing rules themselves come next (project 2: dedup and output filtering), then token estimation (project 3, heuristic only), then baseline benchmarks (project 4, which produces the OQ-14 thresholds).

Order and the heuristic-only estimator were agreed with the owner on 2026-11-30.

## Goals

1. **Policy resolution per item:** level (global `policy.level`, overridden by `adapters.<name>.policy_level` for the item's adapter), the set of enabled rules, and whether the item is excluded.
2. **Exclusions:** by content kind, path and command (`[policy.exclusions]`). An excluded item skips every stage and passes through with a new reason `Excluded`.
3. **Protection rules** (always on, cannot be disabled): `preserve-errors-and-paths`, `preserve-test-failures`, and user `protected_patterns`. They run once, on the original text, before any stage.
4. **Enforcement in the pipeline (approach A, chosen by the owner):** after each stage, the pipeline checks that every protected line is still present, verbatim and in order. If not, that stage's change is discarded, a warning is logged, and the pipeline continues with the previous text.
5. **Rule catalogue and `[rules]` config:** the five rule IDs from rule-engine.md, their kind (filtering or protection) and default levels (policy-engine.md table). `rules.enabled` / `rules.disabled` adjust the per-level default; unknown IDs are rejected at validation.

## Non-goals

- Any filtering rule implementation (`collapse-repeated-lines`, `collapse-duplicate-diagnostics`, `limit-output-length`): project 2. This project only names them in the catalogue and resolves whether each is enabled.
- Dedup, token estimation, benchmarks, session-scope behavior.
- Filling the new item metadata (path, command) from real agents: adapters do that in Phase 3.

## Anti-goals

- A protected line ever disappearing or changing in the output, at any level, including when a stage is buggy.
- An excluded item being changed in any way.
- Inventing a numeric threshold (OQ-14).
- A new dependency where the existing ones suffice.

## Approaches considered (for protection)

| Approach | Trade-off | Decision |
|---|---|---|
| **A. Line-level protection, verified by the pipeline** | Simple rules; one central guarantee; granularity is whole lines | **Chosen** |
| B. Split the text into protected/unprotected segments; stages see only unprotected ones | Strongest by construction; breaks rules that need context across a protected line, and marker placement gets complicated | Rejected |
| C. Each rule checks protection itself | Least code; a buggy rule silently loses content | Rejected (violates preservation) |

## Design

### Core: item metadata

`ContentItem` gains `source: ItemSource { command: Option<String>, path: Option<String> }` (`Default` = both `None`). Exclusions by path or command apply only when the field is present.

### Core: `policy/` module

- `PolicyResolver::new(&Config) -> Result<PolicyResolver, ConfigError>`: compiles exclusion globs, protected patterns and the rule set. `Config::validate` calls it, so a config that validates always builds a resolver (one source of truth for both).
- `PolicyResolver::resolve(&ContentItem) -> ResolvedPolicy { level, enabled_rules, excluded: Option<Exclusion>, protected: ProtectedLines }`. Pure and deterministic; no I/O.
- Adapter name = the session ID prefix before the first `:` (same rule as `SessionRecord::agent`).
- Precedence: exclusion > protection > level (policy-engine.md).
- **Globs without a new dependency:** globs are translated to regexes with the existing `regex` crate; everything other than the wildcards below is escaped. Matching errs toward **excluding more**, because a missed exclusion modifies content the user asked to leave alone (an anti-goal), while an extra exclusion only loses some reduction. Designer's calls:
  - **Paths:** `**` matches any characters including `/`; `*` and `?` stop at `/`. The pattern may match the whole path **or any suffix of it that starts after a `/`** (gitignore-like), so `secrets/**` matches `secrets/key`, `src/secrets/key` and `/home/u/proj/secrets/key`, and `*.lock` matches `Cargo.lock` in any directory. Paths are compared with `/` separators (`\` becomes `/` for matching only). Matching ignores case on every platform (Unicode simple case folding). *Revised after review: `\` in patterns is also a separator, wildcards match newlines, a match covers everything below it (so `secrets` and `secrets/` work), `**/` may match nothing, and paths are also checked with `.`, `..` and repeated separators collapsed.*
  - **Commands:** matched against the whole command string as given by the adapter, trimmed. `*` matches any characters (including `/` and spaces) and `?` one character, so `cargo test*` matches `cargo test --manifest-path crates/x/Cargo.toml`. Case-sensitive (command names are case-sensitive on the platforms that matter).
  - Adapters send paths as they have them (absolute or relative); the core does not relativize.

### Core: `rules/` module

- `RuleId` catalogue: `collapse-repeated-lines`, `collapse-duplicate-diagnostics`, `limit-output-length` (filtering); `preserve-errors-and-paths`, `preserve-test-failures` (protection). Default enablement per level follows the policy-engine.md table.
- Protection rules return the indices of protected lines in the original text:
  - `preserve-errors-and-paths`: lines with an error/warning severity marker, stack-frame lines, and lines containing a file path with a line number. The exact patterns are the builder's call, written as named regexes and covered by fixtures shaped like rustc/cargo, Python tracebacks, Node/TypeScript, Go and JUnit-style output (synthetic).
  - `preserve-test-failures`: failing-test name lines, assertion/expected/actual lines, panic/failure locations, and failure summary lines, again with synthetic fixtures for cargo test, pytest, Jest and Go test.
  - `protected_patterns`: any line containing a match.
- `ProtectedLines`: the protected line texts in original order.

### Core: pipeline changes

- `StagedPipeline::new(resolver: PolicyResolver, stages, events)` replaces the `PolicyLevel` argument.
- `optimize`: resolve the policy first. Excluded → pass through with `PassThroughReason::Excluded`, no stage runs. Otherwise `StageContext` carries the `ResolvedPolicy` (stages ask `ctx.policy.is_enabled(RuleId)` and read `ctx.policy.level`).
- After each stage: every **distinct** protected line must still appear in the stage's output as a **whole line, verbatim**, and the distinct protected lines must appear in the order of their first occurrence (checked as an ordered subsequence of the output's lines). On failure the stage's output is discarded (the item continues with the previous text), a warning names the stage and item (never content), and the stage is reported as not applied. A stage *error* keeps today's behavior (whole item passes through).
  - **Identical copies may merge.** If a protected line occurs several times, keeping one copy satisfies the check. This follows deduplication-engine.md ("never merges two units that contain distinct protected spans") and rule-engine.md (`collapse-duplicate-diagnostics`: identical diagnostics become one entry plus a count): distinct protected content is never lost, exact repeats may collapse.
  - **Markers go on their own line.** A marker such as `[repeated N times]` must not be appended to a protected line, because the line must stay verbatim. Project 2's rules put markers on a separate line.
  - `ProtectedLines` therefore stores the distinct protected line texts in order of first occurrence.
- `ItemOutcome` and storage gain the `excluded` code (the `code_enum!` macro keeps codes in sync).

### Config

- **Effective rules = (level defaults ∪ `rules.enabled`) − `rules.disabled`.** `enabled` adds to the level's defaults, it does not replace them (configuration.md: "Explicitly enabled rules", default "level-dependent"). The comment in `config/default.toml` (`empty = defaults for the policy level`) is reworded to match.
- A rule ID listed in both `enabled` and `disabled` is rejected at validation (ambiguous intent).
- Validation also rejects unknown rule IDs and invalid globs; preservation rules still cannot be disabled.
- No new keys.

### Runtime and CLI

The service's pipeline builder passes `PolicyResolver::new(cfg)` instead of the level. Reload rebuilds the resolver with the pipeline (already how reload works).

## Testing (AGENTS.md §3.4)

- Table-driven: each level × each rule → enabled/disabled per policy-engine.md, plus `rules.enabled` / `rules.disabled` overrides and adapter level overrides.
- Exclusions: kind, path and command; an excluded item is unchanged at `Advanced`; precedence.
- Protection fixtures per tool family; near-misses that must not be protected (for example whether a "0 errors" summary line counts is the builder's call, but it must be decided explicitly in a test).
- Enforcement: a deliberately bad stage that drops or edits a protected line has its change discarded at every level; a good stage's change is kept; protected order is checked; a stage that collapses identical copies of a protected line (keeping one, marker on its own line) is kept; appending a marker to a protected line is discarded.
- Rule resolution: `enabled` adds, `disabled` removes, a rule in both lists is rejected.
- Exclusion globs: suffix matching, ASCII case-insensitive paths, command `*` crossing `/`.
- Determinism of resolution and of the whole pipeline.
- Glob translation unit tests (including `**`, `*`, `?`, escaping, Windows separators).

## Left to the builder

Exact protection regexes and fixtures; module/file layout inside `policy/` and `rules/`; names of private helpers; log wording (no content).

## Open questions

None blocking. Marker format for later elisions stays with Phase 3 (rule-engine.md).
