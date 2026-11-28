# Writing a Custom Adapter

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Third-party adapter authors  ·  **Roadmap phase(s):** Phase 3 — Agent Integration  ·  **Up:** [Integrations index](README.md)

---

## When to Write One

README "Planned Integrations": **Other Agents — Custom adapter interface.** The "Extensible" principle says new integrations can be added independently. Write a custom adapter for any coding agent that is not covered by the built-in [OpenCode](opencode.md), [Claude Code](claude-code.md), or [Codex CLI](codex-cli.md) adapters.

## Two Ways to Integrate

| Approach | When | How |
|---|---|---|
| **In-tree Rust adapter** | You want it shipped with LimitMeNoi | Implement `AgentAdapter` in a new module of `limitmenoi-adapters` |
| **Out-of-process adapter** | The agent's integration surface is in another language, or you maintain it separately | Speak the [local protocol](communication-protocol.md) directly over HTTP or IPC |

Both use the same event model and are held to the same contract.

## Step by Step

1. **Survey the agent's supported mechanisms.** Fill in a verification checklist like the one in [claude-code.md](claude-code.md#verification-checklist), using only the agent's official documentation.
2. **Declare capabilities.** Set each field of `AdapterCapabilities` ([adapter-interface.md](adapter-interface.md#capability-negotiation)) honestly. Declaring `can_modify_output = false` is fine. The adapter then runs in observation-only mode.
3. **Map events.** Translate the agent's events to `SessionStart`, `ToolOutput`, `ContextSnapshot`, `SessionEnd`. Set `ContentKind` when you know it, so the [Output Engine](../architecture/subsystems/output-engine.md) can apply the right rules.
4. **Choose a transport.** IPC where available; loopback HTTP otherwise ([communication-protocol.md](communication-protocol.md#transports)).
5. **Implement fail-open.** Every error, timeout, or absent service results in the agent receiving the original content ([fail-open contract](adapter-interface.md#fail-open-contract)).
6. **Preserve markers.** Never strip elision markers from optimized content.
7. **Add configuration.** Add an `[adapters.<your-name>]` section ([configuration.md](../architecture/configuration.md#adaptersname)).
8. **Run the contract tests.** The shared adapter contract suite must pass ([adapter-interface.md](adapter-interface.md#testing-an-adapter)).
9. **Document it.** Add `docs/integrations/<agent>.md` following the structure of the built-in adapter docs, including its verification checklist.

## Proposed Interface (in-tree)

```rust
// Illustrative only — not a committed API.
pub struct MyAgentAdapter { /* … */ }

impl AgentAdapter for MyAgentAdapter {
    fn name(&self) -> &str { "my_agent" }
    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            tool_output: true,
            can_modify_output: false, // observation-only until verified
            context_access: false,
            session_events: true,
            provider_usage: false,
        }
    }
    async fn on_event(&self, event: AgentEvent) -> AdapterResponse {
        // translate → forward to core → translate back; never block the agent
        todo!()
    }
}
```

## Rules for Every Adapter

- Use only officially supported mechanisms of the agent. Do not patch, wrap, or intercept agent internals in unsupported ways.
- Never modify or delete the agent's conversation history or memory.
- Never edit agent configuration without showing the change to the user and getting confirmation.
- Never send data anywhere but the local LimitMeNoi runtime.
- Follow [AGENTS.md](../../AGENTS.md) for Git workflow and testing.

## Open Questions

- Whether out-of-tree adapters can be loaded dynamically, or only through the protocol — decided in Phase 3 alongside [OQ-01](../architecture/open-questions.md#oq-01).

## Traceability

| Section in this doc | README section |
|---|---|
| When to Write One | [Planned Integrations](../../README.md#planned-integrations), [Project Goals](../../README.md#project-goals) (Extensible, Agent Agnostic) |
| Two Ways to Integrate, Step by Step | [Integration Strategy](../../README.md#integration-strategy), [Communication](../../README.md#communication) |
| Rules for Every Adapter | [What LimitMeNoi Is Not](../../README.md#what-limitmenoi-is-not), [Security and Privacy](../../README.md#security-and-privacy) |
| Roadmap | [Development Roadmap](../../README.md#development-roadmap) Phase 3 ("Define the adapter interface") |
