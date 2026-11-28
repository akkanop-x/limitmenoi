# Codex CLI Integration

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Codex CLI users, adapter authors  ·  **Roadmap phase(s):** Phase 3 — Agent Integration  ·  **Up:** [Integrations index](README.md)

---

## Integration Direction

README "Planned Integrations": **Codex CLI — Supported hooks and integration mechanisms.**

The adapter uses only mechanisms that Codex CLI officially supports. Specific hooks, events, and payloads are **not** stated here as fact. They are in the [Verification Checklist](#verification-checklist) and must be confirmed against Codex CLI's official documentation before implementation ([OQ-09](../architecture/open-questions.md#oq-09)).

## Module

`crates/tokenmenoi-adapters/src/codex/`

## Expected Capabilities (to verify)

| Capability | Value | Notes |
|---|---|---|
| `tool_output` | To verify | Is command/tool output observable by an integration? |
| `can_modify_output` | To verify | Can that output be replaced before the model sees it? If not, observation-only mode. |
| `context_access` | To verify | Is session context exposed? |
| `session_events` | To verify | Are session lifecycle events exposed? |
| `provider_usage` | To verify | Is provider-reported usage exposed? |

## Integration Flow (Proposed)

The flow depends on the verified mechanism. Two Proposed shapes, to be chosen after verification:

1. **Hook-based:** same pattern as [Claude Code](claude-code.md#integration-flow-proposed) — a short-lived `tokenmenoi hook codex` entrypoint forwards events to the service.
2. **Other supported mechanism:** if Codex CLI exposes a different supported integration point, the adapter maps it to the same `AgentEvent` model.

```mermaid
sequenceDiagram
    participant CX as Codex CLI
    participant I as Supported integration point (to verify)
    participant Rt as TokenMeNoi Runtime
    CX->>I: tool/command output (if exposed)
    I->>Rt: ToolOutput
    alt optimized within timeout
        Rt-->>I: Optimized
        I-->>CX: optimized output (if modification is supported)
    else error / timeout / service down
        I-->>CX: original output
    end
```

## Installation & Configuration (Proposed)

```toml
[adapters.codex]
enabled = true
```

Any change to Codex CLI's own configuration is shown to the user and confirmed before it is written.

## Limitations

- TokenMeNoi will not read, modify, or delete Codex CLI's conversation history.
- Without an output-modification point, the integration is measurement-only.
- All behavior is fail-open ([adapter-interface.md](adapter-interface.md#fail-open-contract)).

## Verification Checklist

Answer each item from Codex CLI's official documentation before implementing:

- [ ] Which hooks or integration mechanisms are officially supported?
- [ ] Which events fire around command/tool execution, and what do they receive?
- [ ] Can an integration modify the output passed to the model?
- [ ] Is a session identifier available?
- [ ] What are the timeout and failure semantics?
- [ ] Where is the integration configured?

## Open Questions

- [OQ-09](../architecture/open-questions.md#oq-09) — Codex CLI mechanism inventory.
- [OQ-01](../architecture/open-questions.md#oq-01) — transport.

## Traceability

| Section in this doc | README section |
|---|---|
| Integration Direction | [Planned Integrations](../../README.md#planned-integrations) |
| Module | [Repository Structure](../../README.md#repository-structure) (`codex/`) |
| Expected Capabilities, Verification Checklist | [Integration Strategy](../../README.md#integration-strategy) |
| Limitations | [What TokenMeNoi Is Not](../../README.md#what-tokenmenoi-is-not) |
| Roadmap | [Development Roadmap](../../README.md#development-roadmap) Phase 3 |
