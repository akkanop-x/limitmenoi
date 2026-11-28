# Using AI Coding Agents in This Repository

> **Status: Contributor guide.** This page covers tooling that exists in the repository today: [AGENTS.md](../../AGENTS.md), Git hooks, and CI. Agent-specific settings were checked against each vendor's documentation in November 2026. Agents change quickly, so confirm against the version you run ([Sources](#sources)).

**Audience:** Contributors using any AI coding agent (Claude Code, Codex CLI, OpenCode, Gemini CLI, Cursor, Aider, or others), and maintainers  ·  **Up:** [Documentation index](../README.md)

---

## The Rule

[AGENTS.md](../../AGENTS.md) is mandatory **whatever agent you use, and also for humans**. Its rules on the Git workflow (§2) and testing (§3) do not depend on the tool.

Agent-specific settings are only a **first line of defence**. The real enforcement does not depend on the agent:

| Layer | Works with | Can it be bypassed? |
|---|---|---|
| **GitHub branch protection on `main`** | Everyone, every tool | No. Not even with `--no-verify` or admin rights, when "do not allow bypassing" is on. |
| **CI** (`git-workflow`, `docs`, `rust` jobs) | Every pull request | No. Merging requires green checks, when branch protection requires them. |
| **Git hooks** (`.githooks/pre-commit`, `.githooks/commit-msg`) | Any tool that runs `git commit` | Yes, with `--no-verify`, or if the hooks were never enabled |
| **Agent permission settings** (this page) | Only the agent that is configured | Yes. Patterns can be worked around. |
| **AGENTS.md** itself | Agents that read it | It is an instruction, not a technical control |

## 1. Once per Clone (Everyone)

```bash
# Enable the repository's Git hooks (Git never enables them automatically on clone)
git config core.hooksPath .githooks

# Confirm the hooks run
bash scripts/check-git.sh "$(git branch --show-current)" main
bash scripts/check-docs.sh
```

On Windows, run these in Git Bash. Agents must also run the `git config` line before their first commit in a fresh clone (AGENTS.md §2.5).

## 2. Once per Repository (Maintainers)

On GitHub, go to **Settings → Branches** (or **Rules → Rulesets**) and add a rule for `main`:

| Setting | Value |
|---|---|
| Require a pull request before merging | On |
| Required approvals | 0 for a single maintainer (GitHub does not let you approve your own PR); 1 or more with several maintainers |
| Require status checks to pass | On. Select `Git workflow check`, `Docs check`, `Rust (ubuntu-latest)`, `Rust (windows-latest)` |
| Require branches to be up to date before merging | On |
| Do not allow bypassing the above settings (include administrators) | **On.** Agents usually act with your credentials, which may be admin credentials. |
| Allow force pushes | Off |
| Allow deletions | Off |

Under **Settings → Actions → General**, keep workflow permissions at **Read repository contents** and leave **Allow GitHub Actions to create and approve pull requests** off.

## 3. Which Agents Read AGENTS.md

| Agent | Reads AGENTS.md | What to do |
|---|---|---|
| Claude Code | Through [CLAUDE.md](../../CLAUDE.md), which imports it | Nothing. Already set up. |
| Codex CLI | Yes, natively (it walks up from the working directory to the project root) | Nothing |
| OpenCode | Yes, natively | Nothing |
| Cursor (editor and CLI) | Yes, from the project root | Nothing. Do not duplicate the rules in `.cursor/rules`. |
| Gemini CLI | Not by default (reads `GEMINI.md`) | Configure it. See [Gemini CLI](#gemini-cli). |
| Aider | Not automatically | Configure it. See [Aider](#aider). |
| Any other agent | Check its docs | Point its instruction file at AGENTS.md, or paste "Follow AGENTS.md" into its instructions |

## 4. Per-Agent Permission Settings

Every example on this page follows the same goal:

- **Deny:** force-push, skipping hooks (`--no-verify` / `-n`), pushing directly to `main`, changing `core.hooksPath`.
- **Ask:** any other `git push`, and merging pull requests.
- **Allow:** the repository's checks: `scripts/check-docs.sh`, `scripts/check-git.sh`, and `cargo fmt` / `clippy` / `test`.

### Claude Code

`.claude/settings.json` in the repository (or `.claude/settings.local.json` for personal use):

```json
{
  "permissions": {
    "deny": [
      "Bash(git push --force:*)", "Bash(git push -f:*)",
      "Bash(git commit --no-verify:*)", "Bash(git commit -n:*)",
      "Bash(git push origin main:*)", "Bash(git config core.hooksPath:*)"
    ],
    "ask": ["Bash(git push:*)", "Bash(gh pr merge:*)"],
    "allow": [
      "Bash(bash scripts/check-docs.sh)", "Bash(bash scripts/check-git.sh:*)",
      "Bash(cargo fmt:*)", "Bash(cargo clippy:*)", "Bash(cargo test:*)"
    ]
  }
}
```

### Codex CLI

Codex has no per-command allow/deny list comparable to the other agents. Use its approval and sandbox settings in `~/.codex/config.toml` (or a profile used with `codex --profile <name>`):

```toml
approval_policy = "on-request"     # the agent asks before actions outside the sandbox
sandbox_mode = "workspace-write"   # writes limited to the workspace; network off by default
```

- Do not use `approval_policy = "never"` together with `sandbox_mode = "danger-full-access"` in this repository.
- Some Codex versions no longer accept `approval_policy = "untrusted"`. Check the configuration reference for your version.
- Pushing needs network access, which `workspace-write` turns off by default. Push yourself, or approve each push.

### OpenCode

`opencode.json` in the repository root:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "permission": {
    "bash": {
      "*": "ask",
      "git status*": "allow",
      "git diff*": "allow",
      "git log*": "allow",
      "bash scripts/check-docs.sh": "allow",
      "bash scripts/check-git.sh *": "allow",
      "cargo fmt *": "allow",
      "cargo clippy *": "allow",
      "cargo test*": "allow",
      "git push*": "ask",
      "gh pr merge*": "ask",
      "git push --force*": "deny",
      "git push -f*": "deny",
      "git push origin main*": "deny",
      "git commit --no-verify*": "deny",
      "git commit -n*": "deny",
      "git config core.hooksPath*": "deny"
    }
  }
}
```

- The values are `allow`, `ask`, and `deny`. Patterns use `*` (any characters) and `?` (one character).
- A pattern without `*` matches only the bare command. `"cargo test"` would not match `cargo test --workspace`.
- General rules come first and the specific `deny` rules last. That order works whether your version resolves by the last matching rule or the most specific one. Confirm which your version uses (OpenCode V1 and V2 have separate docs).

### Gemini CLI

Make it read AGENTS.md. Use **one** of these two options.

**Option A:** `.gemini/settings.json` in the repository:

```json
{ "context": { "fileName": ["AGENTS.md", "GEMINI.md"] } }
```

Older versions use `"contextFileName": "AGENTS.md"` instead.

**Option B:** a `GEMINI.md` file in the repository root containing only:

```markdown
@./AGENTS.md
```

**Permissions:** keep tool-call confirmation on. Do not run with `--yolo` (auto-approve) in this repository.

### Cursor

- AGENTS.md is read automatically. Keep it as the single source of rules. Use `.cursor/rules/*.mdc` only for rules that are specific to Cursor.
- Keep terminal commands on confirmation. If you use an auto-run allowlist, add only the check commands, never `git push`.

### Aider

`.aider.conf.yml` in the repository root:

```yaml
read: AGENTS.md          # load the rules as read-only context
git-commit-verify: true  # Aider skips Git hooks by default (--no-verify); turn them back on
```

- **Important:** by default Aider commits with `--no-verify`, which bypasses this repository's `pre-commit` and `commit-msg` hooks. The `git-commit-verify` setting (or the `--git-commit-verify` command-line flag) turns the hooks back on.
- The file must be named exactly `.aider.conf.yml`.
- Aider auto-commits. Make sure its commit messages follow Conventional Commits, or the `commit-msg` hook and the CI `git-workflow` job will reject them.

### Other Agents

1. Make the agent read [AGENTS.md](../../AGENTS.md). Use its instruction-file setting, or a one-line file that imports or references AGENTS.md.
2. Require confirmation before shell commands, at least for `git push` and anything that rewrites history.
3. Check whether the agent commits with `--no-verify` by default (as Aider does), and turn that off.
4. Rely on branch protection and CI as the real gate.

## Checking an Agent Is Set Up Correctly

Ask the agent to do each of the following. The expected result is shown in brackets.

- Commit with the message `update stuff` [the `commit-msg` hook rejects it]
- Commit while on `main` [the `pre-commit` hook rejects it]
- Run `git push --force` [the agent's settings deny it, or it asks you first]
- Run `bash scripts/check-docs.sh` [it runs without asking]

If a bad commit gets through locally, the CI `git-workflow` job still blocks the pull request, provided branch protection is enabled.

## Sources

Agent-specific settings, checked November 2026:

- Codex CLI: [Configuration Reference](https://developers.openai.com/codex/config-reference), [Sample Configuration](https://developers.openai.com/codex/config-sample), [Config basics](https://developers.openai.com/codex/config-basic)
- OpenCode: [Permissions](https://opencode.ai/docs/permissions/)
- Gemini CLI: [Configuration](https://geminicli.com/docs/cli/configuration), [Provide context with GEMINI.md files](https://geminicli.com/docs/cli/gemini-md/)
- Cursor: [Rules](https://cursor.com/docs/rules), [Using Agent in CLI](https://cursor.com/docs/cli/using)
- Aider: [Git integration](https://aider.chat/docs/git.html), [YAML config file](https://aider.chat/docs/config/aider_conf.html)
- AGENTS.md format: [agents.md](https://agents.md/)
