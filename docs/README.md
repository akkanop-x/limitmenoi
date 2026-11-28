# LimitMeNoi Documentation

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../README.md).

**Audience:** Everyone  ·  **Roadmap phase(s):** All

---

These documents expand the project [README.md](../README.md) into design specifications for LimitMeNoi, a Rust-native, local-first background service that reduces unnecessary token consumption across AI coding agents. **Nothing described here is implemented.** There are no published benchmarks, releases, or usage statistics.

## How to Read These Docs

| You are… | Read in this order |
|---|---|
| **New to the project** | [Architecture overview](architecture/overview.md) → [Roadmap](roadmap.md) |
| **An architect / reviewer** | [Overview](architecture/overview.md) → [Workspace & crates](architecture/workspace-and-crates.md) → the [subsystem specs](architecture/README.md#subsystems) → [Open questions](architecture/open-questions.md) |
| **A Rust contributor** | [AGENTS.md](../AGENTS.md) → [Workspace & crates](architecture/workspace-and-crates.md) → [Configuration](architecture/configuration.md) → the subsystem for your [roadmap phase](roadmap.md) |
| **An adapter author** | [Adapter interface](integrations/adapter-interface.md) → [Communication protocol](integrations/communication-protocol.md) → your agent's doc or [custom adapters](integrations/custom-adapters.md) |
| **A benchmark contributor** | [Methodology](benchmarks/methodology.md) → [Metrics](benchmarks/metrics.md) → [Datasets](benchmarks/datasets.md) |
| **Using an AI coding agent** | [AGENTS.md](../AGENTS.md) → [AI agent setup](contributing/ai-agents.md) |
| **A security reviewer** | [Security & privacy](architecture/security-and-privacy.md) → [Communication protocol](integrations/communication-protocol.md) → [Session Manager](architecture/subsystems/session-manager.md) |

## All Documents

**Architecture** — [index](architecture/README.md)

- [overview.md](architecture/overview.md) — system context, principles, non-goals, pipeline
- [workspace-and-crates.md](architecture/workspace-and-crates.md) — crate boundaries
- [configuration.md](architecture/configuration.md) — `config/default.toml` schema (Proposed)
- [security-and-privacy.md](architecture/security-and-privacy.md) — security architecture
- [open-questions.md](architecture/open-questions.md) — unresolved decisions register
- Subsystems: [Core](architecture/subsystems/core.md) · [Context Engine](architecture/subsystems/context-engine.md) · [Output Engine](architecture/subsystems/output-engine.md) · [Token Estimator](architecture/subsystems/token-estimator.md) · [Deduplication Engine](architecture/subsystems/deduplication-engine.md) · [Rule Engine](architecture/subsystems/rule-engine.md) · [Policy Engine](architecture/subsystems/policy-engine.md) · [Session Manager](architecture/subsystems/session-manager.md) · [Analytics Engine](architecture/subsystems/analytics-engine.md)

**Integrations** — [index](integrations/README.md)

- [adapter-interface.md](integrations/adapter-interface.md) · [communication-protocol.md](integrations/communication-protocol.md) · [opencode.md](integrations/opencode.md) · [claude-code.md](integrations/claude-code.md) · [codex-cli.md](integrations/codex-cli.md) · [custom-adapters.md](integrations/custom-adapters.md)

**Benchmarks** — [index](benchmarks/README.md)

- [methodology.md](benchmarks/methodology.md) · [metrics.md](benchmarks/metrics.md) · [datasets.md](benchmarks/datasets.md)

**Contributing**

- [contributing/ai-agents.md](contributing/ai-agents.md) — setting up Claude Code, Codex CLI, OpenCode, Gemini CLI, Cursor, Aider, or other agents to follow AGENTS.md; Git hooks and branch protection

**Planning**

- [roadmap.md](roadmap.md) — README phases mapped to specifications

## Documentation Conventions

- **Status banner:** every document starts with the Planning / Pre-development banner.
- **Proposed:** any design detail not stated in the README (type names, config keys, endpoints, message shapes) is marked **Proposed**. Rust snippets are illustrative, not committed APIs.
- **Open questions:** decisions the README leaves open are tracked as `OQ-NN` in [open-questions.md](architecture/open-questions.md). They are not answered by assumption.
- **Traceability:** every document ends with a table linking its sections to README sections.
- **No fabricated figures:** no savings percentages, performance targets, or results. Estimated tokens are always distinguished from provider-reported usage.
- **Checks:** `bash scripts/check-docs.sh` enforces these conventions. It runs in the pre-commit hook and CI ([AGENTS.md](../AGENTS.md) §3).

## README Coverage

| README section | Covered by |
|---|---|
| [Overview](../README.md#overview) | [overview.md](architecture/overview.md#purpose--scope) |
| [The Problem](../README.md#the-problem) | [overview.md](architecture/overview.md#problem-statement) |
| [Project Goals](../README.md#project-goals) | [overview.md](architecture/overview.md#design-principles) |
| [What LimitMeNoi Is Not](../README.md#what-limitmenoi-is-not) | [overview.md](architecture/overview.md#non-goals), [policy-engine.md](architecture/subsystems/policy-engine.md), [session-manager.md](architecture/subsystems/session-manager.md) |
| [Architecture](../README.md#architecture) | [overview.md](architecture/overview.md), all [subsystem specs](architecture/README.md#subsystems) |
| [Integration Strategy](../README.md#integration-strategy) | [integrations/](integrations/README.md) |
| [Communication](../README.md#communication) | [communication-protocol.md](integrations/communication-protocol.md) |
| [Technology Stack](../README.md#technology-stack) | [workspace-and-crates.md](architecture/workspace-and-crates.md#shared-dependencies-proposed) |
| [Repository Structure](../README.md#repository-structure) | [workspace-and-crates.md](architecture/workspace-and-crates.md) |
| [Development Roadmap](../README.md#development-roadmap) | [roadmap.md](roadmap.md) |
| [Performance and Benchmarking](../README.md#performance-and-benchmarking) | [benchmarks/](benchmarks/README.md) |
| [Security and Privacy](../README.md#security-and-privacy) | [security-and-privacy.md](architecture/security-and-privacy.md) |
| [Design Philosophy](../README.md#design-philosophy) | [overview.md](architecture/overview.md#design-principles) |
| [Contributing](../README.md#contributing) | [AGENTS.md](../AGENTS.md), [custom-adapters.md](integrations/custom-adapters.md) |
| [Project Status](../README.md#project-status) | Status banner on every document; [methodology.md](benchmarks/methodology.md#publication-policy) |
| [License](../README.md#license) | [open-questions.md OQ-13](architecture/open-questions.md#oq-13) |
| [Vision](../README.md#vision) | [overview.md](architecture/overview.md#purpose--scope) |

## Open Questions

See [open-questions.md](architecture/open-questions.md).

## Traceability

| Section in this doc | README section |
|---|---|
| Introduction | [Overview](../README.md#overview), [Project Status](../README.md#project-status) |
| All Documents | [Repository Structure](../README.md#repository-structure) (`docs/architecture`, `docs/integrations`, `docs/benchmarks`) |
| README Coverage | All README sections |
