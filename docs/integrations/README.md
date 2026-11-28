# Integrations

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Adapter authors, users of supported agents  ·  **Roadmap phase(s):** Phase 3 — Agent Integration  ·  **Up:** [Documentation index](../README.md)

---

TokenMeNoi is an independent background service, not an extension tied to one coding agent. Agent-specific adapters connect it to each agent, because "not every agent provides access to the same internal context or lifecycle events" (README "Integration Strategy").

| Document | Purpose | Audience | Phase |
|---|---|---|---|
| [adapter-interface.md](adapter-interface.md) | Adapter contract: capabilities, events, lifecycle, fail-open, versioning, contract tests | Adapter authors | 3 |
| [communication-protocol.md](communication-protocol.md) | HTTP (Axum), local IPC, named pipes, Unix domain sockets; envelope, endpoints, errors | Adapter & runtime contributors | 3, 5 |
| [opencode.md](opencode.md) | OpenCode — native plugin or supported integration interface | OpenCode users, adapter authors | 3 |
| [claude-code.md](claude-code.md) | Claude Code — hooks and supported integration mechanisms | Claude Code users, adapter authors | 3 |
| [codex-cli.md](codex-cli.md) | Codex CLI — supported hooks and integration mechanisms | Codex CLI users, adapter authors | 3 |
| [custom-adapters.md](custom-adapters.md) | Step-by-step guide for other agents | Third-party adapter authors | 3 |

Agent-specific mechanism details are not stated as fact in these documents. Each agent document has a verification checklist to complete against that agent's official documentation.

## Open Questions

[OQ-01](../architecture/open-questions.md#oq-01) (transport), [OQ-07](../architecture/open-questions.md#oq-07), [OQ-08](../architecture/open-questions.md#oq-08), [OQ-09](../architecture/open-questions.md#oq-09) (agent mechanisms), [OQ-10](../architecture/open-questions.md#oq-10) (authentication).

## Traceability

| Section in this doc | README section |
|---|---|
| Introduction and document table | [Integration Strategy](../../README.md#integration-strategy), [Planned Integrations](../../README.md#planned-integrations), [Communication](../../README.md#communication) |
