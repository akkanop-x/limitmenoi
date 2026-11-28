# OpenCode Integration

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** OpenCode users, adapter authors  ·  **Roadmap phase(s):** Phase 3 — Agent Integration  ·  **Up:** [Integrations index](README.md)

---

## Integration Direction

README "Planned Integrations": **OpenCode — Native plugin or supported integration interface.**

The adapter uses only interfaces that OpenCode officially supports. This document describes what the adapter must achieve. OpenCode-specific mechanism details are **not** stated here as fact. They are listed in the [Verification Checklist](#verification-checklist) and must be confirmed against OpenCode's official documentation before implementation ([OQ-07](../architecture/open-questions.md#oq-07)).

## Module

`crates/limitmenoi-adapters/src/opencode/`

## Expected Capabilities (to verify)

| Capability | Value | Notes |
|---|---|---|
| `tool_output` | To verify | Does the plugin/integration surface expose tool results before they reach the model? |
| `can_modify_output` | To verify | Can the integration replace a tool result? If not, observation-only mode. |
| `context_access` | To verify | Is session context exposed to integrations? |
| `session_events` | To verify | Are session lifecycle events available? |
| `provider_usage` | To verify | Is provider-reported usage exposed? |

## Integration Flow (Proposed)

```mermaid
sequenceDiagram
    participant OC as OpenCode
    participant P as OpenCode integration (plugin or supported interface)
    participant Rt as LimitMeNoi Runtime
    OC->>P: session start (if exposed)
    P->>Rt: SessionStart
    OC->>P: tool result (if exposed)
    P->>Rt: ToolOutput
    alt optimized within timeout
        Rt-->>P: Optimized
        P-->>OC: optimized result (if modification is supported)
    else error / timeout / service down
        P-->>OC: original result
    end
    OC->>P: session end (if exposed)
    P->>Rt: SessionEnd
```

The OpenCode-side component is written in whatever language OpenCode's integration interface requires. It talks to the Rust runtime over the [local protocol](communication-protocol.md) (HTTP or IPC). The adapter logic that normalizes events lives in the Rust module above.

## Installation & Configuration (Proposed)

```toml
[adapters.opencode]
enabled = true
# policy_level = "balanced"   # optional per-agent override
```

Installation steps for the OpenCode side depend on its plugin/integration mechanism and will be documented after verification.

## Limitations

- LimitMeNoi will not read, modify, or delete OpenCode's internal conversation history.
- If the integration surface does not allow modifying tool results, LimitMeNoi runs in observation-only mode: it reports estimated potential savings and changes nothing.
- All behavior is fail-open ([adapter-interface.md](adapter-interface.md#fail-open-contract)).

## Verification Checklist

Answer each item from OpenCode's official documentation before implementing:

- [ ] Which integration mechanism is officially supported (plugin system, or another interface)?
- [ ] Which events are exposed (session start/end, before/after tool execution)?
- [ ] Can a tool result be modified or replaced before it reaches the model?
- [ ] Is a session identifier available?
- [ ] Is provider-reported token usage available?
- [ ] What are the timeout and error semantics of the integration point?
- [ ] How is the integration installed and enabled by a user?

## Open Questions

- [OQ-07](../architecture/open-questions.md#oq-07) — OpenCode integration surface.
- [OQ-01](../architecture/open-questions.md#oq-01) — transport.

## Traceability

| Section in this doc | README section |
|---|---|
| Integration Direction | [Planned Integrations](../../README.md#planned-integrations) |
| Module | [Repository Structure](../../README.md#repository-structure) (`opencode/`) |
| Expected Capabilities, Verification Checklist | [Integration Strategy](../../README.md#integration-strategy) ("Integration capabilities will depend on the interfaces exposed by each agent") |
| Limitations | [What LimitMeNoi Is Not](../../README.md#what-limitmenoi-is-not), [8. Session Manager](../../README.md#8-session-manager) |
| Roadmap | [Development Roadmap](../../README.md#development-roadmap) Phase 3 |
