# Subsystem 8 — Session Manager

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../../README.md).

**Audience:** Core contributors, adapter authors  ·  **Roadmap phase(s):** Phase 1 — Foundation (state & storage), Phase 4 — Context Intelligence (handoff)  ·  **Up:** [Architecture overview](../overview.md)

---

## Ownership Boundary

README: the Session Manager "maintains optimization-related session state **without assuming ownership or direct modification of an agent's complete internal conversation history**."

A LimitMeNoi *session* is LimitMeNoi's own record of the optimization work it did alongside one agent session. It is not a copy of, or a replacement for, the agent's conversation.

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

## Implementation (Phase 1)

`limitmenoi-core` module `session` holds the logic and `limitmenoi-storage` module `database` the SQLite persistence:

- **Records.** `SessionRecord`: identifier, agent (the identifier's prefix before the first `:`, or `unknown`), state (`active`, `dormant`, `ended`), start, last activity and end times. `ItemRecord`: item ID, kind, outcome (`optimized` or the pass-through reason), original and returned sizes in bytes, and the names of applied operations. Neither has a field for content, and the database schema has no column for it. `storage.persist_content` and the fingerprint index arrive with the stages that need them (Phase 2).
- **Lifecycle.** `SessionManager::resolve` finds or creates a session and marks it active; `record` saves the session and appends an item record in one write; `end` marks it ended. An ended session that receives another item becomes active again. `recover` (service start, called before anything else) purges expired sessions, then loads the rest; active ones become dormant until their next item.
- **Identifiers.** Session and item IDs are stored and may appear in warnings, so adapters must supply opaque, non-secret IDs. Limits on ID length and characters, and caps on sessions and items, belong at the transport boundary (Phase 3) with values from [OQ-14](../open-questions.md#oq-14).
- **Retention.** A session expires when its *last activity* is more than `session.retention` ago; it is deleted with all its item records. Purges run at service start and whenever a new session starts while an expired one is known. A fixed periodic interval waits for [OQ-14](../open-questions.md#oq-14). `analytics.retention` applies once analytics records exist (Phase 5). `purge` deletes one session or all on request.
- **Fail-open.** A storage error never stops optimization: session state stays in memory, a warning is logged once per outage, and storage is tried again on the next operation (items recorded during the outage are not persisted). Deletion is the exception: `purge` returns the storage error, so a caller can tell the user that data may still be on disk. A stored record that cannot be decoded is skipped at load (quarantined): it is replaced if its session resumes, or deleted by retention.
- **Storage.** The database is `limitmenoi.db` in `storage.data_dir`, schema-versioned with `PRAGMA user_version` (created inside an `IMMEDIATE` transaction, so two processes opening a new database cannot both create it); a database from a newer version is refused. It uses WAL with `synchronous = NORMAL` and `secure_delete`: deleted records are zeroed when their pages are written back to the database file, and an explicit `purge` checkpoints the write-ahead log so this happens immediately (best effort; until a checkpoint, older page images can remain in the `-wal` file). After a failed expiry purge, the next new session retries it. All calls block, and the runtime makes them off the async executor.
- **In the service.** `limitmenoi-runtime` module `sessions` runs a dedicated writer thread that owns the database connection and the `SessionManager`. At start it opens the database, recovers sessions and purges expired ones. The service then sends it one `ItemRecord` per item, for every outcome (optimized or passed through, including items that arrive while shutting down), with the result the agent received, and never waits for it. On exit, records already queued are written before the process stops. With no data directory, or a database that cannot be opened, session state is kept in memory and a warning is logged. The database location and `session.retention` are read at start; a reload does not change them. The queue to the writer is unbounded until [OQ-14](../open-questions.md#oq-14) gives a measured limit. Adapters do not report session starts and ends yet (Phase 3), so sessions are created by their first item and become dormant at restart.
- **On request.** `limitmenoi data purge --all` or `--session <id>` deletes sessions and their item records from the database and names the database it purged (a missing database is reported and not created); `limitmenoi data path` prints its location. Stop the service first for a complete purge: a running service keeps recording new items for sessions it already knows, and while it has the database open the write-ahead log may keep copies of deleted records. The command detects the second case and prints a warning. `storage.data_dir` must be absolute, so the service and the command always resolve the same database.
- **Cancellation.** If a caller abandons an item before its result is ready (possible once transports exist, Phase 3), no outcome event or item record is reported for it.

## Session Identification

*All content in this section is **Proposed**.*

- Agents that expose a session identifier: the adapter passes it through, namespaced by adapter (`<adapter>:<agent-session-id>`).
- Agents that do not: the adapter derives a stable ID (Proposed: from process and working directory), or the Session Manager issues one on `SessionStart`.

## Session Recovery

*All content in this section is **Proposed**.*

On service restart, active sessions are reloaded from SQLite as `Dormant` and resume when the next item with the same ID arrives. Recovery restores the fingerprint index and history, so session-scope behavior continues correctly.

## Context Handoff Metadata

The `HandoffPackage` is assembled with the [Context Engine](context-engine.md) from stored metadata: unresolved errors, key file paths, latest test status, and an optimization summary (estimated tokens, labelled). By default, `ErrorRef` is a reference (item ID, span offsets, fingerprint), not error text. The package can show the error text only while the content is still available in the running session, or when `storage.persist_content = true`. It is offered to the user or agent through the adapter or CLI. LimitMeNoi never injects it into an agent's history by itself.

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

`limitmenoi-core/src/session/` (logic). Persistence is in `limitmenoi-storage/src/database/` (SQLite).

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
| Ownership Boundary | [8. Session Manager](../../../README.md#8-session-manager), [What LimitMeNoi Is Not](../../../README.md#what-limitmenoi-is-not) |
| Purpose, Responsibilities, Session Recovery, Context Handoff Metadata | [8. Session Manager](../../../README.md#8-session-manager) |
| Preservation Invariants | [Security and Privacy](../../../README.md#security-and-privacy) |
| Crate & Module Location | [Repository Structure](../../../README.md#repository-structure), [Technology Stack](../../../README.md#technology-stack) (SQLite) |
| Roadmap Phase | [Development Roadmap](../../../README.md#development-roadmap) Phases 1, 4 |
