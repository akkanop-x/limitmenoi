# Rules and Policy Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Per-item policy resolution (level, enabled rules, exclusions) and line-level protection enforced by the core pipeline, so later stages can reduce content without ever losing protected lines.

**Architecture:** New `limitmenoi-core` modules `rules/` (rule catalogue, rule resolution, protection rules) and `policy/` (glob translation, `PolicyResolver`, `ResolvedPolicy`). `StagedPipeline` resolves the policy before any stage, passes excluded items through, and after each stage discards changes that lose a protected line. Runtime and CLI only change how the pipeline is built.

**Tech Stack:** Rust 2024, existing `regex`, `serde`, `toml`, `tracing`. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-30-rules-and-policy-design.md` (approved 2026-11-30). Background: `docs/architecture/subsystems/{policy-engine,rule-engine}.md`, `docs/architecture/configuration.md`.

## Global Constraints

- AGENTS.md: test-first; before each commit run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `bash scripts/check-docs.sh`. Conventional Commits with trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- `limitmenoi-core` stays synchronous and depends on no workspace crate and no Tokio.
- No new dependency. Globs are translated to `regex`.
- No numeric thresholds (OQ-14): `limit-output-length` is catalogued, never given a default threshold.
- Logs never contain content (only IDs, stage names, rule IDs, counts).
- Rule IDs (exact): `collapse-repeated-lines`, `collapse-duplicate-diagnostics`, `limit-output-length`, `preserve-errors-and-paths`, `preserve-test-failures`.
- Default enablement (policy-engine.md): Safe = {`collapse-repeated-lines`}; Balanced and Advanced = {`collapse-repeated-lines`, `collapse-duplicate-diagnostics`, `limit-output-length`}; protection rules always on.
- Effective filtering rules = (level defaults ∪ `rules.enabled`) − `rules.disabled`.
- Lines are split on `\n`; for every comparison a trailing `\r` is ignored.

## Review Focus

- CRLF text: a stage that keeps a protected line but changes `\r\n` to `\n` must not count as a violation (Task 3 test `crlf_line_endings_do_not_count_as_a_change`).
- A user `protected_patterns` regex that could span lines (`(?s)`) is applied per line, so it never protects or misses based on neighbours (Task 3 test `user_patterns_are_matched_line_by_line`).
- Windows paths (`C:\Proj\Secrets\key.pem`) against `secrets/**` must be excluded (Task 2 test `windows_paths_and_case_are_matched`).
- Empty input and input without a trailing newline (Task 5 test `empty_and_unterminated_input_pass_the_protection_check`).
- Rule IDs written with other case or spaces (`" Limit-Output-Length "`) resolve to the catalogue entry, like the existing preservation check (Task 1 test `rule_ids_ignore_case_and_surrounding_spaces`).

---

### Task 1: Rule catalogue and rule resolution

**Files:**
- Create: `crates/limitmenoi-core/src/rules/mod.rs`, `crates/limitmenoi-core/src/rules/tests.rs`
- Modify: `crates/limitmenoi-core/src/lib.rs` (`pub mod rules;`), `crates/limitmenoi-core/src/config/mod.rs` (`validate_rules`, `RulesConfig` doc comment), `crates/limitmenoi-core/src/config/tests.rs`, `config/default.toml` (the `enabled = []` comment), `docs/architecture/configuration.md` (`[rules]`)

**Interfaces:**
- Produces:
  - `code_enum! { pub enum RuleId { CollapseRepeatedLines => "collapse-repeated-lines", CollapseDuplicateDiagnostics => "collapse-duplicate-diagnostics", LimitOutputLength => "limit-output-length", PreserveErrorsAndPaths => "preserve-errors-and-paths", PreserveTestFailures => "preserve-test-failures", } }` deriving `Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord`.
  - `pub enum RuleKind { Filtering, Protection }`; `impl RuleId { pub const fn kind(self) -> RuleKind; pub fn from_config(name: &str) -> Option<RuleId> }` (`from_config` trims and ASCII-lowercases, then `parse`).
  - `pub struct RuleSet(BTreeSet<RuleId>)` deriving `Debug, Clone, PartialEq, Eq, Default`, with `pub fn contains(&self, rule: RuleId) -> bool` and `pub fn iter(&self) -> impl Iterator<Item = RuleId> + '_`.
  - `pub fn default_rules(level: PolicyLevel) -> RuleSet` (filtering rules only, per Global Constraints).
  - `pub fn effective_rules(level: PolicyLevel, config: &RulesConfig) -> RuleSet` (protection rules never appear in a `RuleSet`; they always run).

- [ ] **Step 1: Write failing tests** in `rules/tests.rs`:
  - `default_rules_follow_the_policy_table`: Safe → `[CollapseRepeatedLines]`; Balanced and Advanced → `[CollapseRepeatedLines, CollapseDuplicateDiagnostics, LimitOutputLength]` (compare `iter().collect::<Vec<_>>()`).
  - `enabled_adds_to_the_level_defaults`: Safe with `enabled = ["limit-output-length"]` → `[CollapseRepeatedLines, LimitOutputLength]`.
  - `disabled_removes_from_the_level_defaults`: Balanced with `disabled = ["collapse-duplicate-diagnostics"]` → `[CollapseRepeatedLines, LimitOutputLength]`.
  - `rule_ids_ignore_case_and_surrounding_spaces`: `RuleId::from_config(" Limit-Output-Length ") == Some(RuleId::LimitOutputLength)`; `from_config("nope") == None`.
  - `protection_rules_are_protection`: both `Preserve*` are `RuleKind::Protection`, the other three `Filtering`.
  - In `config/tests.rs`: `rejects_unknown_rule_ids` (key `rules.enabled` for `enabled = ["nope"]`; key `rules.disabled` for `disabled = ["nope"]`) and `rejects_a_rule_both_enabled_and_disabled` (key `rules.enabled` when `collapse-repeated-lines` is in both).
- [ ] **Step 2: Run** `cargo test -p limitmenoi-core --lib rules` and `cargo test -p limitmenoi-core --lib config::tests::rejects` — FAIL (compile errors count).
- [ ] **Step 3: Implement** the Interfaces in `rules/mod.rs`; extend `validate_rules`: unknown ID → `invalid("rules.enabled" | "rules.disabled", …)`; ID in both → `invalid("rules.enabled", …)`; keep the preservation check. Reword the `RulesConfig.enabled` doc and the `default.toml` comment to "added to the defaults for the policy level". In `configuration.md` `[rules]`, add one sentence with the formula and the both-lists rejection.
- [ ] **Step 4: Run** `cargo test --workspace` and `bash scripts/check-docs.sh` — PASS (including `shipped_default_toml_matches_built_in_defaults`).
- [ ] **Step 5: Commit** `feat(core): add the rule catalogue and rule resolution`.

### Task 2: Exclusion globs

**Files:**
- Create: `crates/limitmenoi-core/src/policy/mod.rs` (for now only `mod glob; pub use glob::{CommandGlob, PathGlob};`), `crates/limitmenoi-core/src/policy/glob.rs` (inline `#[cfg(test)] mod tests`)
- Modify: `crates/limitmenoi-core/src/lib.rs` (`pub mod policy;`)

**Interfaces:**
- Produces:
  - `pub struct PathGlob` with `pub fn new(pattern: &str) -> Result<PathGlob, String>` and `pub fn is_match(&self, path: &str) -> bool`.
  - `pub struct CommandGlob` with `pub fn new(pattern: &str) -> Result<CommandGlob, String>` and `pub fn is_match(&self, command: &str) -> bool`.

- [ ] **Step 1: Write failing tests** in `glob.rs`:
  - `double_star_crosses_directories`: `secrets/**` matches `secrets/key`, `secrets/a/b`, `src/secrets/key`, `/home/u/proj/secrets/key`; not `secretsx/key`, not `mysecrets/key`.
  - `single_star_stays_in_one_directory`: `*.lock` matches `Cargo.lock`, `a/b/Cargo.lock`; `src/*.rs` matches `src/main.rs`, `x/src/main.rs`; not `src/a/main.rs`.
  - `question_mark_is_one_character`: `file?.txt` matches `file1.txt`; not `file12.txt`, not `file/.txt`.
  - `other_characters_are_literal`: `a+b(1).txt` matches `a+b(1).txt`; not `aab1.txt`.
  - `windows_paths_and_case_are_matched`: `secrets/**` matches `C:\Proj\Secrets\key.pem`.
  - `command_star_matches_everything`: `cargo test*` matches `cargo test` and `  cargo test --manifest-path crates/x/Cargo.toml `; not `cargo build`; `Cargo test*` does not match `cargo test`.
- [ ] **Step 2: Run** `cargo test -p limitmenoi-core --lib policy::glob` — FAIL.
- [ ] **Step 3: Implement.** Path: body with `**` → `.*`, `*` → `[^/]*`, `?` → `[^/]`, everything else `regex::escape`d; regex `(?i)^(?:.*/)?<body>$`; `is_match` replaces `\` with `/` first. Command: `*` → `.*`, `?` → `.`, regex `^<body>$`; `is_match` trims. `new` returns the regex error text on failure.
- [ ] **Step 4: Run** the module tests and clippy — PASS.
- [ ] **Step 5: Commit** `feat(core): translate exclusion globs to regexes`.

### Task 3: Protection rules

**Files:**
- Create: `crates/limitmenoi-core/src/rules/protect.rs`, `crates/limitmenoi-core/src/rules/protect_tests.rs`
- Modify: `crates/limitmenoi-core/src/rules/mod.rs` (`mod protect; pub use protect::{ProtectedLines, protect};`)

**Interfaces:**
- Produces:
  - `pub struct ProtectedLines` deriving `Debug, Clone, PartialEq, Eq, Default`: the distinct protected lines (trailing `\r` removed) in order of first occurrence. `pub fn lines(&self) -> &[String]`; `pub fn is_empty(&self) -> bool`; `pub fn preserved_in(&self, output: &str) -> bool` — true iff the lines appear in order as whole lines of `output` (walk `output.split('\n')`, trailing `\r` removed, advancing an index into `lines`).
  - `pub fn protect(text: &str, user_patterns: &[regex::Regex]) -> ProtectedLines`: a line is protected if `preserve-errors-and-paths`, `preserve-test-failures` or any user pattern (applied to that single line) matches.

- [ ] **Step 1: Write failing tests** in `protect_tests.rs` (synthetic inline snippets; assert exact protected lines and at least one unprotected line per family):
  - `rustc_errors_and_locations`: `error[E0308]: mismatched types`, `  --> src/main.rs:4:18`, ``warning: unused variable: `x` `` protected; `   Compiling foo v0.1.0` not.
  - `python_traceback`: `Traceback (most recent call last):`, `  File "app.py", line 3, in <module>`, `ZeroDivisionError: division by zero` protected.
  - `node_and_typescript`: `src/index.ts(3,7): error TS2322: Type 'string' is not assignable to type 'number'.`, `    at Object.<anonymous> (/app/index.js:3:9)` protected.
  - `go_build_and_test`: `./main.go:5:2: undefined: foo`, `--- FAIL: TestAdd (0.00s)`, `    main_test.go:9: got 3, want 4` protected; `ok  	example.com/m	0.002s` not.
  - `cargo_test_failures`: `test tests::adds ... FAILED`, `thread 'tests::adds' panicked at src/lib.rs:10:9:`, ``assertion `left == right` failed``, `  left: 3`, ` right: 4`, `test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s` protected; `test tests::other ... ok` not.
  - `pytest_and_jest`: `FAILED tests/test_x.py::test_add - assert 3 == 4`, `E       assert 3 == 4`, `  ● adds › works`, `    Expected: 4`, `    Received: 3` protected; `tests/test_x.py::test_ok PASSED` not.
  - `zero_error_summaries_are_not_protected`: `0 errors`, `Found 0 errors.` not protected (decision: a zero count carries no failure detail).
  - `user_patterns_are_matched_line_by_line`: pattern `(?s)ACME-\d+.*end` protects `code ACME-42 end`; in the text `ACME-42\nend` neither line is protected.
  - `duplicates_are_listed_once_in_first_occurrence_order`: text `E1\nok\nE2\nE1` with user pattern `^E\d` → `lines() == ["E1", "E2"]`.
  - `preserved_in_checks_order_and_whole_lines`: protected `["E1","E2"]`: `"x\nE1\ny\nE2"` → true; `"E2\nE1"` → false; `"E1 [repeated 2 times]\nE2"` → false; `"E1\n[repeated 2 times]\nE2"` → true.
  - `crlf_line_endings_do_not_count_as_a_change`: protect `"E1\r\nok\r\n"` with `^E\d`; `preserved_in("E1\nok\n")` → true.
- [ ] **Step 2: Run** `cargo test -p limitmenoi-core --lib rules::protect` — FAIL.
- [ ] **Step 3: Implement** with named `regex::Regex` statics (`std::sync::LazyLock`), one per signal: severity markers, stack frames, path-with-line (`path:N`, `path:N:N`, `path(N,N)`), and test-failure lines. Exact patterns are the implementer's; the tests above are the contract, including the zero-count exclusion.
- [ ] **Step 4: Run** the module tests and clippy — PASS.
- [ ] **Step 5: Commit** `feat(core): add protection rules for errors, paths and test failures`.

### Task 4: Item source and policy resolution

**Files:**
- Create: `crates/limitmenoi-core/src/policy/resolve.rs`, `crates/limitmenoi-core/src/policy/tests.rs`
- Modify: `crates/limitmenoi-core/src/model.rs` (`ItemSource`, `ContentItem.source`), `crates/limitmenoi-core/src/lib.rs` (re-export `ItemSource`), `crates/limitmenoi-core/src/policy/mod.rs`, `crates/limitmenoi-core/src/config/mod.rs` (`validate` builds a resolver; drop the duplicate protected-pattern loop from `validate_patterns`), every `ContentItem { … }` literal in the workspace (add `source: ItemSource::default()`), `docs/architecture/subsystems/policy-engine.md` ("Implementation (Phase 2)" paragraph)

**Interfaces:**
- Consumes: `RuleSet`, `effective_rules` (Task 1); `PathGlob`, `CommandGlob` (Task 2); `ProtectedLines`, `protect` (Task 3).
- Produces:
  - `pub struct ItemSource { pub command: Option<String>, pub path: Option<String> }` deriving `Debug, Clone, PartialEq, Eq, Default`; `ContentItem` gains `pub source: ItemSource`.
  - `pub enum Exclusion { ContentKind, Path, Command }` deriving `Debug, Clone, Copy, PartialEq, Eq` (the mechanism only, never content).
  - `pub struct ResolvedPolicy { pub level: PolicyLevel, pub rules: RuleSet, pub excluded: Option<Exclusion>, pub protected: ProtectedLines }` deriving `Debug, Clone, PartialEq, Eq`; `pub fn is_enabled(&self, rule: RuleId) -> bool`.
  - `pub struct PolicyResolver` with `pub fn new(config: &Config) -> Result<PolicyResolver, ConfigError>`, `pub fn resolve(&self, item: &ContentItem) -> ResolvedPolicy`, and `pub fn fixed(level: PolicyLevel) -> PolicyResolver` (no exclusions, no user patterns, level defaults).

- [ ] **Step 1: Write failing tests** in `policy/tests.rs`:
  - `level_comes_from_the_adapter_override_then_the_global_level`: `[policy] level="safe"`, `[adapters.codex] policy_level="advanced"`; session `codex:1` → Advanced; `claude_code:1` → Safe; session without `:` → Safe.
  - `rules_follow_the_resolved_level`: the Advanced item's `rules == default_rules(Advanced)`.
  - `content_kind_exclusion`: `content_kinds=["build_log"]`, a BuildLog item → `excluded == Some(Exclusion::ContentKind)`.
  - `path_and_command_exclusions_apply_only_when_known`: `paths=["secrets/**"]`, `commands=["make secret*"]`; `path=Some("/p/secrets/k")` → `Path`; `command=Some("make secrets")` → `Command`; `ItemSource::default()` → `None`.
  - `exclusion_wins_over_protection_and_level`: an Advanced item matching an exclusion reports `excluded`.
  - `protected_lines_include_user_patterns`: `protected_patterns=["ACME-\\d+"]` protects `ACME-7 happened`.
  - `resolution_is_deterministic`: resolving the same item twice gives equal results.
  - In `config/tests.rs`: `invalid_protected_pattern_is_still_reported_with_its_index` (key `policy.exclusions.protected_patterns[0]` for `"("`).
- [ ] **Step 2: Run** `cargo test -p limitmenoi-core --lib policy` — FAIL.
- [ ] **Step 3: Implement** in `policy/resolve.rs`. Adapter name = session ID prefix before the first `:` (missing or empty → no override). `Config::validate` ends with `PolicyResolver::new(self).map(drop)`; errors use the keys `policy.exclusions.protected_patterns[i]`, `policy.exclusions.paths[i]`, `policy.exclusions.commands[i]`. Add `source` to every `ContentItem` literal.
- [ ] **Step 4: Run** `cargo test --workspace`, clippy, `check-docs` — PASS.
- [ ] **Step 5: Commit** `feat(core): resolve the policy for each item`.

### Task 5: Pipeline enforcement and exclusion pass-through

**Files:**
- Modify: `crates/limitmenoi-core/src/pipeline.rs` (+ tests), `crates/limitmenoi-core/tests/pipeline_logging.rs`, `crates/limitmenoi-core/src/session/mod.rs` and `session/tests.rs`, `crates/limitmenoi-runtime/src/service.rs` and `service/tests.rs`, `crates/limitmenoi-cli/src/main.rs`, `docs/architecture/subsystems/core.md`, `docs/architecture/subsystems/rule-engine.md`

**Interfaces:**
- Consumes: `PolicyResolver`, `ResolvedPolicy`, `Exclusion` (Task 4).
- Produces:
  - `StagedPipeline::new(resolver: PolicyResolver, stages: Vec<Box<dyn Stage>>, events: Box<dyn EventSink>) -> StagedPipeline`.
  - `StageContext.policy: ResolvedPolicy` (replaces `PolicyLevel`).
  - `PassThroughReason::Excluded(Exclusion)`; `ItemOutcome::Excluded => "excluded"`.
  - Runtime and CLI builders: `PolicyResolver::new(cfg)`; on `Err` (impossible for a validated config) log an error and fall back to `PolicyResolver::fixed(cfg.policy.level)`. No panic.

- [ ] **Step 1: Write failing tests:**
  - `pipeline.rs` `excluded_items_skip_every_stage`: config `content_kinds=["test_result"]`; a counting stage that appends `|x`; result unchanged, outcome `PassedThrough(Excluded(Exclusion::ContentKind))`, counter 0, event `ItemPassedThrough` with that reason.
  - `a_stage_that_drops_a_protected_line_is_discarded`: input `"error: boom\nnoise\nnoise"`; stage 1 drops lines containing `error`; stage 2 appends `|ok`; result `"error: boom\nnoise\nnoise|ok"`, `applied` holds only stage 2's operation, outcome `Optimized`; at Safe, Balanced and Advanced.
  - `a_stage_that_edits_a_protected_line_is_discarded`: a stage appending ` [x2]` to the protected line → change discarded.
  - `collapsing_identical_protected_lines_is_kept`: `"error: boom\nerror: boom"` → stage output `"error: boom\n[repeated 2 times]"` is kept.
  - `empty_and_unterminated_input_pass_the_protection_check`: `""` and `"error: x"` through an identity stage → `Optimized`, unchanged.
  - `pipeline_is_deterministic_with_protection`: same input twice → equal results.
  - `tests/pipeline_logging.rs` `discarded_stage_logs_a_warning_without_content`: the warning names the stage and item ID and does not contain `boom`.
  - `session/tests.rs`: `storage_codes_round_trip` asserts `ItemOutcome::ALL.len() == 6`; `every_pass_through_reason_maps_to_an_outcome` adds `Excluded(Exclusion::Path)` → `ItemOutcome::Excluded`.
  - runtime `service/tests.rs` `excluded_items_are_recorded_as_excluded`: `start_recording` with `[policy.exclusions]\ncontent_kinds = ["terminal_output"]\n` → `recorded_outcomes == [ItemOutcome::Excluded]`.
- [ ] **Step 2: Run** `cargo test --workspace` — FAIL.
- [ ] **Step 3: Implement.** `optimize`: resolve first; excluded → emit `ItemPassedThrough` and return `OptimizationResult::pass_through(item.body, PassThroughReason::Excluded(e))` without running stages. `run_stages`: after a successful stage, if `!ctx.policy.protected.preserved_in(&out.content)`, `tracing::warn!(item_id, session_id, stage, "stage changed a protected line; its change is discarded")` and keep the previous content and operations. Update every `StagedPipeline::new` caller. Docs: core.md (enforcement, `Excluded`), rule-engine.md ("Implementation (Phase 2)": protection rules in `limitmenoi-core` module `rules`; distinct protected lines kept verbatim and in order; identical copies may merge; markers on their own line).
- [ ] **Step 4: Run** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `bash scripts/check-docs.sh` — all PASS.
- [ ] **Step 5: Commit** `feat(core): enforce protected lines and pass excluded items through`.
- [ ] **Step 6: Push and open the PR** (Phase 2, roadmap item "Implement configurable optimization rules and policies"), confirm CI is green, then stop for the owner's review (no self-review, no merge).
