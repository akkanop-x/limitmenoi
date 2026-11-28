# AGENTS.md — Rules for AI Coding Agents and Contributors

These rules apply to every AI coding agent (Claude Code, Codex CLI, OpenCode, and others) and every human contributor working in this repository. They are **mandatory**. When a rule here conflicts with a default habit of your tool, this file wins. When it conflicts with an explicit instruction from the repository owner in the current session, ask before deviating.

---

## 1. Project Context

- **TokenMeNoi** is a Rust-native, local-first background service that optimizes token and context usage for AI coding agents.
- **Status: Planning / Pre-development.** Nothing is implemented yet. See [README.md](README.md).
- **Source of truth:** [README.md](README.md). Design specifications live in [docs/](docs/README.md). If code, docs, and README disagree, README wins until it is deliberately updated.
- **Never fabricate:** no invented benchmark results, token-savings percentages, latency figures, usage statistics, or "implemented" claims. README: *"TokenMeNoi will not claim specific token savings until reproducible measurements are available."*

---

## 2. Git Workflow (Mandatory)

All work goes through Git. No change is finished until it is committed on a branch.

### 2.1 Branches

- **Never commit directly to `main`.** `main` changes only through reviewed pull requests. See §2.5 for how this is enforced.
- Create one branch per unit of work, named `<type>/<short-kebab-description>`:

| Type | Use for |
|---|---|
| `feat/` | New functionality |
| `fix/` | Bug fixes |
| `docs/` | Documentation only |
| `test/` | Tests only |
| `refactor/` | Behavior-preserving code changes |
| `perf/` | Performance work |
| `bench/` | Benchmark harness or datasets |
| `chore/` / `ci/` | Tooling, dependencies, CI |

- Branch from an up-to-date `main`. Rebase or merge `main` before opening a PR if it has moved.

### 2.2 Commits

- Use **Conventional Commits**: `<type>(<scope>): <summary>`. Examples:
  - `feat(engine): add hash-based duplicate detection`
  - `test(rules): cover preservation of test-failure blocks`
  - `docs(architecture): specify policy engine exclusions`
- Scope is a crate or area, for example `core`, `engine`, `adapters`, `runtime`, `storage`, `cli`, `config`, `bench`, `ci`, or a docs section (`architecture`, `integrations`, `benchmarks`). Use lowercase.
- Keep commits small and atomic. Each commit should build and pass the checks in §3.
- Commit the tests together with the code they cover (or before it). Never in a later "add tests" commit.
- Commit `Cargo.lock` (this is a workspace with a binary crate).

### 2.3 Prohibited

- `git push --force` to `main` or to any branch someone else uses. Use `--force-with-lease` on your own branches only.
- `--no-verify`, or disabling or bypassing hooks and CI checks.
- Rewriting published history on `main`.
- Committing secrets, `.env` files, credentials, API keys, local databases, `target/`, or editor/agent scratch directories.
- Committing generated session data or real command output that may contain sensitive information. Benchmark datasets must be synthetic or scrubbed (see [docs/benchmarks/datasets.md](docs/benchmarks/datasets.md)).
- Merging your own PR without the checks in §3 passing.

### 2.4 Pull Requests

Every PR to `main` must:

1. Pass every check in §3 (CI runs them; run them locally first).
2. Describe **what** changed and **why**, and list the README section or doc it implements.
3. State the roadmap phase it belongs to (Phase 1–5, see [docs/roadmap.md](docs/roadmap.md)).
4. Include tests for every behavior change, or explain why none is possible.
5. Update docs in the same PR when behavior, configuration, or interfaces change.

Open an issue before a large architectural change (README "Contributing").

### 2.5 Enforcement

These rules apply whether or not a tool enforces them. Agents must follow them even in a fresh clone where the hooks are not yet enabled.

| Layer | What it enforces | Requires |
|---|---|---|
| `.githooks/pre-commit` | Branch name (blocks `main`/`master` and names not matching `<type>/<description>`); docs and Rust checks (§3.1) | `git config core.hooksPath .githooks` once per clone. **Agents: run this before your first commit in a clone.** |
| `.githooks/commit-msg` | Conventional Commits subject | Same as above |
| CI `git-workflow` job | Branch name and every commit subject in the PR (`scripts/check-git.sh`) | Runs on every pull request |
| CI `docs` and `rust` jobs | §3.1 checks | Runs on every pull request and push to `main` |
| GitHub branch protection on `main` | No direct pushes; PR required; CI checks required before merge | Configured by a repository admin in GitHub settings (not stored in this repository) |

Run the Git check manually with `bash scripts/check-git.sh "$(git branch --show-current)" main`.

Setting up a specific agent (Claude Code, Codex CLI, OpenCode, Gemini CLI, Cursor, Aider, or another) to follow these rules is covered in [docs/contributing/ai-agents.md](docs/contributing/ai-agents.md). In particular, **Aider skips Git hooks by default** and must be configured.

---

## 3. Testing (Mandatory)

**No change is done until its tests exist, ran, and passed, and you have read the output.** "It should pass" is not evidence.

### 3.1 Required commands

Run all applicable commands before every commit and before claiming a task is complete:

| Check | Command | Applies when |
|---|---|---|
| Docs | `bash scripts/check-docs.sh` | Always |
| Format | `cargo fmt --all -- --check` | Once `Cargo.toml` exists |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | Once `Cargo.toml` exists |
| Tests | `cargo test --workspace` | Once `Cargo.toml` exists |
| Benchmarks | `cargo bench` | When changing optimization logic or performance-sensitive code |

The pre-commit hook ([.githooks/pre-commit](.githooks/pre-commit)) and CI ([.github/workflows/ci.yml](.github/workflows/ci.yml)) run the Docs, Format, Lint and Tests rows automatically. Benchmarks are run manually. The hook only runs once it is enabled, once per clone:

```bash
git config core.hooksPath .githooks
```

### 3.2 Test-first development

1. Write a failing test that describes the behavior.
2. Run it and watch it fail for the expected reason.
3. Write the minimal code to pass.
4. Run the full suite. Everything must pass.
5. Refactor with the suite green, then commit.

### 3.3 Where tests live

| Kind | Location | Purpose |
|---|---|---|
| Unit | `#[cfg(test)] mod tests` inside each crate module | Single function/rule/engine behavior |
| Integration | `tests/` (workspace) and `crates/<crate>/tests/` | Cross-crate pipeline, adapters, API, IPC, storage |
| Benchmarks | `benches/` | Latency, memory, CPU, and token reduction (see [docs/benchmarks/](docs/benchmarks/README.md)) |
| Fixtures | `tests/fixtures/` | Synthetic or scrubbed inputs only |

### 3.4 TokenMeNoi-specific test requirements

Every change to optimization behavior must include tests for each of these that it touches:

- **Preservation:** error messages, relevant file paths, and test-failure details survive every rule at **every** policy level (`Safe`, `Balanced`, `Advanced`).
- **Determinism:** the same input with the same configuration always produces the same output.
- **Policy boundaries:** `Safe` removes only clearly redundant information. User exclusions and protected content are never modified at any level.
- **Fail-open:** if optimization fails or times out, the agent receives the original content unchanged.
- **Token labelling:** estimated tokens are labelled as estimates and never merged with provider-reported usage.
- **Privacy:** sensitive command output does not appear in analytics or diagnostic logs by default.
- **Local-only defaults:** the service does not listen on a network-accessible interface unless explicitly configured.
- **No external calls:** tests must not require network access, cloud services, or an LLM API.
- **Session boundaries:** nothing modifies or deletes an agent's internal conversation history.

### 3.5 Prohibited

- Deleting, skipping, or weakening a failing test to make a build pass.
- `#[ignore]` without a comment giving the reason and a linked issue.
- Tests that depend on wall-clock timing, test order, or the developer's machine state.
- Reporting tests as passing without having run them. If tests fail, say so and include the output.
- Publishing benchmark numbers that were not produced by the reproducible method in [docs/benchmarks/methodology.md](docs/benchmarks/methodology.md).

---

## 4. Design Guardrails

Agents must not introduce designs that violate the README's principles and non-goals:

- **No mandatory LLM** or external API call for basic optimization.
- **Local-first:** no mandatory cloud processing. Communication is local-only by default.
- **Not** an LLM host, a mandatory API gateway, a multi-agent orchestrator, or a replacement for coding agents.
- **Never blindly delete conversation history.**
- **Independent core:** `tokenmenoi-core` must not depend on agent-specific adapter code.
- **Tech stack:** Rust, Tokio, Serde, Clap, Axum, SQLite via Rusqlite (decided in [OQ-02](docs/architecture/open-questions.md#oq-02)), TOML, Tracing. Adding a new major dependency requires a justification in the PR.
- Unresolved decisions are tracked in [docs/architecture/open-questions.md](docs/architecture/open-questions.md). Resolve one there (and in the PR) before you depend on the answer.

---

## 5. Definition of Done

Before you report any task as complete:

- [ ] Work is on a correctly named branch, not `main`.
- [ ] Tests were written first and cover the behavior and the §3.4 requirements it touches.
- [ ] Every applicable command in §3.1 was run and passed, and you read the output.
- [ ] Docs and `config/default.toml` are updated if interfaces or configuration changed.
- [ ] Commits follow Conventional Commits. No secrets or scratch files are committed.
- [ ] Your summary reports what was verified and anything skipped or failing.
