# Adapter Interface Specification

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Adapter authors, runtime contributors  ·  **Roadmap phase(s):** Phase 3 — Agent Integration  ·  **Up:** [Integrations index](README.md)

---

## Why Adapters

README: "Integration capabilities will depend on the interfaces exposed by each agent. Because not every agent provides access to the same internal context or lifecycle events, LimitMeNoi uses agent-specific adapters rather than assuming universal compatibility."

An adapter translates one agent's integration mechanism (plugin API, hooks, wrapper, or other supported interface) into a common, agent-neutral event model. The core never contains agent-specific logic (Design Philosophy #3, "Independent Core").

## Responsibilities of an Adapter

1. Receive data from the agent through that agent's **supported** mechanism only.
2. Convert it to `AgentEvent`s with correct `ContentKind` and metadata.
3. Send events to the LimitMeNoi runtime over the [local protocol](communication-protocol.md).
4. Deliver the optimized (or original) content back to the agent, when the agent's mechanism allows modification.
5. **Fail open:** if LimitMeNoi is unavailable, slow, or returns an error, the agent proceeds with its original data.

An adapter must never modify agent configuration, memory, or conversation history beyond what the agent's own integration mechanism explicitly offers, and never in a way that deletes history.

## Capability Negotiation

*All content in this section is **Proposed**.*

Agents differ, so each adapter declares what it can do. The runtime and core adapt to the declared capabilities instead of assuming them.

| Capability | Meaning | If false |
|---|---|---|
| `tool_output` | The adapter can see tool/command output before the agent's model does | No output optimization for this agent; analytics only |
| `can_modify_output` | The adapter can replace that output with an optimized version | Observation-only mode: LimitMeNoi measures potential savings (estimated) but changes nothing |
| `context_access` | The adapter can share context snapshots the agent exposes | Context Engine works from tool outputs only |
| `session_events` | The adapter receives session start/end events | Sessions are inferred from the first item and idle timeout |
| `provider_usage` | The adapter can relay provider-reported token usage | Only estimates are shown |

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub struct AdapterCapabilities {
    pub tool_output: bool,
    pub can_modify_output: bool,
    pub context_access: bool,
    pub session_events: bool,
    pub provider_usage: bool,
}

pub enum AgentEvent {
    SessionStart { external_session_id: Option<String>, cwd: PathBuf },
    ToolOutput { item: ContentItem },
    ContextSnapshot { item: ContentItem },
    SessionEnd { external_session_id: Option<String> },
}

pub enum AdapterResponse {
    Optimized(OptimizationResult),
    PassThrough { reason: PassThroughReason },
    Ack,
}

pub trait AgentAdapter: Send + Sync {
    fn name(&self) -> &str;
    fn capabilities(&self) -> AdapterCapabilities;
    async fn on_event(&self, event: AgentEvent) -> AdapterResponse;
}
```

## Lifecycle

*All content in this section is **Proposed**.*

`register → handshake → session_start → (tool_output | context_snapshot)* → session_end → shutdown`

```mermaid
sequenceDiagram
    participant Ag as Agent
    participant Ad as Adapter
    participant Rt as LimitMeNoi Runtime
    Ad->>Rt: register(name, version, capabilities)
    Rt-->>Ad: handshake(protocol version, policy level, auth ok)
    Ag->>Ad: session begins (agent mechanism)
    Ad->>Rt: SessionStart
    loop for each tool output / context snapshot
        Ag->>Ad: data (agent mechanism)
        Ad->>Rt: ToolOutput / ContextSnapshot
        alt success within timeout
            Rt-->>Ad: Optimized(result)
            Ad-->>Ag: optimized content (if can_modify_output)
        else error / timeout / service down
            Ad-->>Ag: original content (fail-open)
        end
    end
    Ag->>Ad: session ends (agent mechanism)
    Ad->>Rt: SessionEnd
    Ad->>Rt: shutdown / unregister
```

| Hook | Purpose |
|---|---|
| `register` | Adapter announces name, version, capabilities |
| `handshake` | Runtime confirms protocol version, authentication, effective policy level |
| `session_start` | Create or resume a LimitMeNoi session ([Session Manager](../architecture/subsystems/session-manager.md)) |
| `tool_output` | Optimize one tool/command output |
| `context_snapshot` | Optimize or analyze shared context |
| `session_end` | Close the session; triggers retention bookkeeping |
| `shutdown` | Adapter detaches cleanly |

## Fail-Open Contract

| Situation | Adapter must |
|---|---|
| Runtime not running | Pass the original content through immediately; optionally log once |
| Request exceeds the adapter timeout | Pass the original through; do not retry synchronously |
| Runtime returns `PassThrough` or an error | Pass the original through |
| Response fails schema validation | Pass the original through |

The agent must never wait indefinitely or fail because of LimitMeNoi (README non-goal: "A mandatory API gateway").

## Markers Returned to the Agent

Optimized content contains explicit markers wherever content was elided (see [Rule Engine](../architecture/subsystems/rule-engine.md)). Adapters must not strip these markers. They tell the agent that more information exists and can be re-requested.

## Versioning

*All content in this section is **Proposed**.*

- The adapter protocol has a version in the message envelope ([communication-protocol.md](communication-protocol.md)).
- The runtime supports the current and the previous minor protocol version.
- An incompatible version during handshake → the adapter runs in pass-through mode and logs the mismatch.

## Testing an Adapter

A shared **adapter contract test suite** (Proposed, in `tests/`) runs against every adapter:

- Capability declaration is consistent with behavior.
- Fail-open: runtime down, timeout, malformed response → original content delivered.
- Markers preserved end to end.
- No writes to agent-owned files or history.
- Session start/end mapping.

These tests feed the **Integration Reliability** metric ([metrics.md](../benchmarks/metrics.md#integration-reliability)).

## Open Questions

- [OQ-01](../architecture/open-questions.md#oq-01) — transport.
- [OQ-07](../architecture/open-questions.md#oq-07), [OQ-08](../architecture/open-questions.md#oq-08), [OQ-09](../architecture/open-questions.md#oq-09) — the actual capabilities of each agent.

## Traceability

| Section in this doc | README section |
|---|---|
| Why Adapters | [Integration Strategy](../../README.md#integration-strategy), [Architecture](../../README.md#architecture) |
| Responsibilities, Fail-Open Contract | [What LimitMeNoi Is Not](../../README.md#what-limitmenoi-is-not), [Design Philosophy](../../README.md#design-philosophy) #2, #3 |
| Capability Negotiation | [Integration Strategy](../../README.md#integration-strategy) |
| Lifecycle | [Integration Strategy](../../README.md#integration-strategy), [8. Session Manager](../../README.md#8-session-manager) |
| Testing an Adapter | [Planned Measurements](../../README.md#planned-measurements) (Integration Reliability), [Development Roadmap](../../README.md#development-roadmap) Phase 3 |
