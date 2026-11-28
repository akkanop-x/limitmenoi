# Subsystem 8 — Session Manager

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors, adapter authors  ·  **Roadmap phase(s):** Phase 1 — Foundation (state & storage), Phase 4 — Context Intelligence (handoff)  ·  **Up:** [Architecture overview](../overview.md)

---

## Ownership Boundary

README: the Session Manager "maintains optimization-related session state **without assuming ownership or direct modification of an agent's complete internal conversation history**."

A TokenMeNoi *session* is TokenMeNoi's own record of the optimization work it did alongside one agent session. It is not a copy of, or a replacement for, the agent's conversation.

| The Session Manager stores | The Session Manager never stores or touches |
|---|---|
| Session ID, agent/adapter name, start/end times, working directory | The agent's conversation transcript |
| Per-item optimization records (IDs, kinds, sizes, estimated tokens, applied operations) | The agent's prompts or model responses |
| Fingerprint index for session-scope dedup | Agent configuration or memory files |
| Handoff metadata as references: item IDs, span offsets, and fingerprints for open errors; key paths; test pass/fail counts — not error text unless `storage.persist_content = true` | Anything it was not explicitly given by an adapter |
| Content bodies **only** if `storage.persist_content = true` (off by default) | Content excluded by policy or marked sensitive (never stored, even when `storage.persist_content = true`) |

## Purpose

The Session Manager maintains optimization-related session state so that the pipeline can apply session-scope behavior (deduplication, prioritization), recover after restarts, and prepare context handoff metadata.

## Responsibilities

From README, verbatim:

- Session identification and metadata.
- Context tracking and optimization history.
- Session recovery and context handoff metadata.

## Position in Pipeline

Stage 2, **Session Resolve**: it finds or creates the `SessionRecord` for an incoming item. After stage 9 it appends the item's optimization record to the history.

## Inputs & Outputs (Proposed)

- **Inputs:** adapter events (`SessionStart`, `ToolOutput`, `ContextSnapshot`, `SessionEnd` — see [adapter-interface.md](../../integrations/adapter-interface.md)) and optimization results.
- **Outputs:** `SessionRecord` for the pipeline, `HandoffPackage` on request, and session statistics for [Analytics](analytics-engine.md).

## Session Lifecycle (Proposed)

```mermaid
stateDiagram-v2
    [*] --> Active: SessionStart (or first item with an unknown session ID)
    Active --> Active: items optimized, history appended
    Active --> Ended: SessionEnd
    Active --> Dormant: idle / service restart
    Dormant --> Active: recovery (same session ID resumes)
    Ended --> Purged: retention expired or user purge
    Dormant --> Purged: retention expired or user purge
    Purged --> [*]
```

## Session Identification

*All content in this section is **Proposed**.*

- Agents that expose a session identifier: the adapter passes it through, namespaced by adapter (`<adapter>:<agent-session-id>`).
- Agents that do not: the adapter derives a stable ID (Proposed: from process and working directory), or the Session Manager issues one on `SessionStart`.

## Session Recovery

*All content in this section is **Proposed**.*

On service restart, active sessions are reloaded from SQLite as `Dormant` and resume when the next item with the same ID arrives. Recovery restores the fingerprint index and history, so session-scope behavior continues correctly.

## Context Handoff Metadata

The `HandoffPackage` is assembled with the [Context Engine](context-engine.md) from stored metadata: unresolved errors, key file paths, latest test status, and an optimization summary (estimated tokens, labelled). By default, `ErrorRef` is a reference (item ID, span offsets, fingerprint), not error text. The package can show the error text only while the content is still available in the running session, or when `storage.persist_content = true`. It is offered to the user or agent through the adapter or CLI. TokenMeNoi never injects it into an agent's history by itself.

## Behavior by Policy Level

The Session Manager behaves the same at every level. The level only determines whether session-scope features are used (Advanced enables session-scope dedup).

## Preservation Invariants

1. Never reads, modifies, or deletes an agent's internal conversation history.
2. Stores metadata only by default (`storage.persist_content = false`).
3. Sensitive content is never stored in session records.
4. Retention is enforced, and users can purge sessions on demand.

## Proposed Interface

```rust
// Illustrative only — not a committed API.
pub struct SessionId(String);

pub struct SessionRecord {
    pub id: SessionId,
    pub agent: String,
    pub started_at: Timestamp,
    pub metadata: SessionMetadata,
    pub optimization_history: Vec<OptimizationEvent>,
}

pub struct HandoffPackage {
    pub session: SessionId,
    pub open_errors: Vec<ErrorRef>,
    pub key_paths: Vec<PathRef>,
    pub test_status: Option<TestSummary>,
    pub optimization_summary: OptimizationSummary, // estimated tokens, labelled
}

pub trait SessionManager {
    fn resolve(&self, adapter: &str, external_id: Option<&str>) -> SessionRecord;
    fn record(&self, event: OptimizationEvent);
    fn end(&self, id: &SessionId);
    fn handoff(&self, id: &SessionId) -> HandoffPackage;
    fn purge(&self, filter: PurgeFilter) -> usize;
}
```

## Crate & Module Location

`tokenmenoi-core/src/session/` (logic). Persistence is in `tokenmenoi-storage/src/database/` (SQLite).

## Configuration

`[session]`, `[storage]` — see [configuration.md](../configuration.md#session).

## Metrics Emitted

Active/dormant/ended session counts, items per session, recoveries performed, records purged.

## Failure Modes & Fail-Open Behavior

| Failure | Behavior |
|---|---|
| Storage unavailable | Session state kept in memory for the process lifetime; optimization continues; warning logged |
| Unknown session ID | New session created |
| Corrupt record | Record quarantined; a new session starts; nothing reaches the agent |

## Testing Strategy

- Integration: restart recovery restores the dedup index and history.
- Retention: expired sessions are purged; purge removes all records for a session.
- Privacy: with defaults, no content body is written to the database.
- Boundary: no code path writes to agent-owned files (assert via a filesystem sandbox in tests).

## Roadmap Phase

- Phase 1 — Foundation: "Implement local storage and session management."
- Phase 4 — Context Intelligence: "Implement context handoff."

## Open Questions

- Session ID sources per agent — [OQ-07](../open-questions.md#oq-07), [OQ-08](../open-questions.md#oq-08), [OQ-09](../open-questions.md#oq-09).

Resolved decisions this document depends on: [OQ-11](../open-questions.md#oq-11) (session retention `"7d"`), [OQ-02](../open-questions.md#oq-02) (Rusqlite).

## Traceability

| Section in this doc | README section |
|---|---|
| Ownership Boundary | [8. Session Manager](../../../README.md#8-session-manager), [What TokenMeNoi Is Not](../../../README.md#what-tokenmenoi-is-not) |
| Purpose, Responsibilities, Session Recovery, Context Handoff Metadata | [8. Session Manager](../../../README.md#8-session-manager) |
| Preservation Invariants | [Security and Privacy](../../../README.md#security-and-privacy) |
| Crate & Module Location | [Repository Structure](../../../README.md#repository-structure), [Technology Stack](../../../README.md#technology-stack) (SQLite) |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phases 1, 4 |
