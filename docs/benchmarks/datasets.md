# Benchmark Dataset Design

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Benchmark contributors  ·  **Roadmap phase(s):** Phase 2 (baseline datasets), Phase 5 (publication)  ·  **Up:** [Benchmarks index](README.md)

---

## Purpose

Datasets are the fixed inputs behind every benchmark (Benchmarking Principle #1) and every fidelity test (Principle #5). They must be reproducible, annotated, safe to share, and versioned. No dataset exists yet.

## Categories

Categories follow the [Output Engine](../architecture/subsystems/output-engine.md) content classes, plus context:

| Category | `ContentKind` | Examples of shapes to include |
|---|---|---|
| Terminal output | `TerminalOutput` | progress-bar redraws, long command output, repeated runs of the same command |
| Build logs | `BuildLog` | successful builds, builds with one error, builds with many repeated warnings |
| Diagnostics | `BuildLog` | compiler/linter diagnostics with file paths and line/column positions |
| Test results | `TestResult` | all-pass runs, runs with failures (assertions, panics/exceptions, expected vs actual) |
| Search results | `SearchResult` | many matches, duplicated files, very long lines |
| Repeated outputs | any | sequences of items in one session where content recurs (for session-scope dedup) |
| Context snapshots | `Context` | context bundles containing errors, paths, and unrelated material |

Each category includes **adversarial items**: near-duplicates that must *not* be merged, errors buried in long output, paths that resemble each other, and outputs without trailing newlines.

## Item Format (Proposed)

```text
benches/datasets/<category>/<item-id>/
├── input.txt          # the original content, exactly as produced
├── meta.toml          # content kind, command, exit code, source, license
└── preserve.toml      # must-keep span annotations
```

Session-sequence items use an ordered list of inputs in one directory.

## Annotation Format

`preserve.toml` lists every span that Output Fidelity checks ([metrics.md](metrics.md#output-fidelity)):

```toml
# Proposed format
[[span]]
kind = "error"          # error | path | test_failure | summary | protected
text = "error[E0308]: mismatched types"
# Optional: occurrence index when the same text appears more than once
occurrence = 1

[[span]]
kind = "path"
text = "src/engine/dedup.rs:42:17"
```

Annotation rules:

- Every error message, file path with position, failing test name, assertion message, expected/actual value, and final summary line is annotated.
- Repeated identical spans are all annotated, each with its `occurrence` index. Output Fidelity treats them as a group: one copy plus a repetition marker preserves the group ([metrics.md](metrics.md#output-fidelity)).
- Annotations are reviewed by a second contributor before a dataset version is released.

## Sourcing Rules

- **Synthetic first:** generate outputs by running real tools on purpose-built sample projects that are owned by, or permissively licensed to, the LimitMeNoi project.
- **Permissive sources only:** any third-party output must come from material whose license permits redistribution. Record the source and license in `meta.toml`.
- **No secrets, no personal data:** datasets must not contain credentials, tokens, keys, real usernames, email addresses, hostnames, or private paths.
- **Scrubbing procedure** (for any non-synthetic item):
  1. Replace user-specific paths with neutral ones (for example `/home/user/project`).
  2. Replace usernames, hostnames, emails, and IPs with placeholders.
  3. Run the [sensitive-output detectors](../architecture/security-and-privacy.md#sensitive-output-handling) over the item; any hit blocks inclusion until resolved.
  4. A second contributor reviews the item before merge.
- Never commit real agent session transcripts (see [AGENTS.md](../../AGENTS.md) §2.3).

## Versioning

- Datasets are versioned as a whole (`<name>@<version>`). Any change to inputs or annotations creates a new version.
- Result files record the dataset version. Results from different versions are not compared directly.
- Old versions stay available so that published results remain reproducible.

## Publication

README Principle #6: "Publish benchmark methodology and test datasets where possible." All synthetic and permissively licensed datasets are published with the results. Anything that cannot be published is described (category, size, shape) and runs on it are labelled "unpublished dataset".

## Open Questions

- Which tools and languages the first sample projects cover — chosen in Phase 2 to reflect common usage of the target agents.
- Size of the first dataset release — decided in Phase 2, without targets set in advance.

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose | [Benchmarking Principles](../../README.md#benchmarking-principles) #1, #5 |
| Categories | [3. Output Engine](../../README.md#3-output-engine), [2. Context Engine](../../README.md#2-context-engine) |
| Annotation Format | [Benchmarking Principles](../../README.md#benchmarking-principles) #5, [6. Rule Engine](../../README.md#6-rule-engine) |
| Sourcing Rules | [Security and Privacy](../../README.md#security-and-privacy) |
| Versioning, Publication | [Benchmarking Principles](../../README.md#benchmarking-principles) #6, [Development Roadmap](../../README.md#development-roadmap) Phase 5 |
