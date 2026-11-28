# Claude Code Integration

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Claude Code users, adapter authors  ·  **Roadmap phase(s):** Phase 3 — Agent Integration  ·  **Up:** [Integrations index](README.md)

---

## Integration Direction

README "Planned Integrations": **Claude Code — Hooks and supported integration mechanisms.**

The adapter uses only mechanisms that Claude Code officially supports. This document describes what the adapter must achieve. The specific hook events, their payloads, and whether a hook may replace tool output are **not** stated here as fact. They are in the [Verification Checklist](#verification-checklist) and must be confirmed against Claude Code's official documentation before implementation ([OQ-08](../architecture/open-questions.md#oq-08)).

## Module

`crates/tokenmenoi-adapters/src/claude_code/`

## Expected Capabilities (to verify)

| Capability | Value | Notes |
|---|---|---|
| `tool_output` | To verify | Is there a hook that runs after a tool executes and receives its output? |
| `can_modify_output` | To verify | Can a hook's response alter what the model sees? If not, observation-only mode. |
| `context_access` | To verify | Is any session context exposed to hooks? |
| `session_events` | To verify | Are session start/end hook events available? |
| `provider_usage` | To verify | Is provider-reported usage available to integrations? |

## Integration Flow (Proposed)

Hooks are typically short-lived processes started by the agent. **Proposed** shape: a small hook entrypoint binary (`tokenmenoi hook claude-code`, built from `tokenmenoi-runtime/src/hooks/`) forwards the hook payload to the long-running service and prints the response in the format the agent expects.

```mermaid
sequenceDiagram
    participant CC as Claude Code
    participant H as Hook entrypoint (tokenmenoi hook claude-code)
    participant Rt as TokenMeNoi Runtime
    CC->>H: hook event + payload (mechanism to verify)
    H->>Rt: AgentEvent over IPC / HTTP
    alt optimized within timeout
        Rt-->>H: Optimized
        H-->>CC: response in the agent's expected hook format
    else error / timeout / service down
        H-->>CC: no-op response (original content stands)
    end
```

The hook entrypoint must start quickly, use a strict timeout, and exit successfully with a no-op response on any failure, so that Claude Code is never blocked (fail-open).

## Installation & Configuration (Proposed)

```toml
[adapters.claude_code]
enabled = true
# policy_level = "safe"
```

Registering the hook in Claude Code's own configuration is done by the user, or by a **Proposed** helper command (`tokenmenoi install claude-code`) that shows the exact change and asks for confirmation before writing. The helper must never edit agent configuration silently.

## Limitations

- TokenMeNoi will not read, modify, or delete Claude Code's conversation history or memory files.
- If hooks cannot alter tool output, the integration provides measurement only (estimated tokens, labelled).
- All behavior is fail-open ([adapter-interface.md](adapter-interface.md#fail-open-contract)).

## Verification Checklist

Answer each item from Claude Code's official documentation before implementing:

- [ ] Which hook events exist, and which fire after tool execution with the tool output?
- [ ] What payload does each relevant hook receive (tool name, input, output, session identifier, working directory)?
- [ ] Can a hook response modify or replace the content the model receives? In what format?
- [ ] Are session start/end events available to hooks?
- [ ] What timeout applies to hooks, and how are hook errors and non-zero exits treated?
- [ ] Where is hook configuration stored, and at what scopes (user/project)?
- [ ] Are there other supported integration mechanisms (beyond hooks) relevant to output optimization?

## Open Questions

- [OQ-08](../architecture/open-questions.md#oq-08) — Claude Code hook and mechanism inventory.
- [OQ-01](../architecture/open-questions.md#oq-01) — transport.

## Traceability

| Section in this doc | README section |
|---|---|
| Integration Direction | [Planned Integrations](../../README.md#planned-integrations) |
| Module | [Repository Structure](../../README.md#repository-structure) (`claude_code/`, `runtime/src/hooks/`) |
| Expected Capabilities, Verification Checklist | [Integration Strategy](../../README.md#integration-strategy) |
| Integration Flow | [Architecture](../../README.md#architecture) (Hooks / IPC) |
| Limitations | [What TokenMeNoi Is Not](../../README.md#what-tokenmenoi-is-not), [8. Session Manager](../../README.md#8-session-manager) |
| Roadmap | [Development Roadmap](../../README.md#development-roadmap) Phase 3 |
