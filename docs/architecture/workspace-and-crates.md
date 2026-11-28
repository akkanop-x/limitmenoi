# Rust Workspace & Crate Boundaries

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Rust contributors  ·  **Roadmap phase(s):** Phase 1 — Foundation  ·  **Up:** [Architecture index](README.md)

---

## Workspace Layout

The proposed repository structure is a modular Rust workspace (README "Repository Structure"):

```text
TokenMeNoi/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── CONTRIBUTING.md
├── SECURITY.md
├── config/
│   └── default.toml
├── crates/
│   ├── tokenmenoi-core/
│   │   ├── src/
│   │   │   ├── context/
│   │   │   ├── policy/
│   │   │   ├── rules/
│   │   │   ├── session/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── tokenmenoi-engine/
│   │   ├── src/
│   │   │   ├── optimizer/
│   │   │   ├── dedup/
│   │   │   ├── estimator/
│   │   │   ├── output/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── tokenmenoi-adapters/
│   │   ├── src/
│   │   │   ├── opencode/
│   │   │   ├── claude_code/
│   │   │   ├── codex/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── tokenmenoi-runtime/
│   │   ├── src/
│   │   │   ├── api/
│   │   │   ├── hooks/
│   │   │   ├── ipc/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── tokenmenoi-storage/
│   │   ├── src/
│   │   │   ├── database/
│   │   │   ├── filesystem/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   └── tokenmenoi-cli/
│       ├── src/
│       │   └── main.rs
│       └── Cargo.toml
├── tests/
├── benches/
└── docs/
    ├── architecture/
    ├── integrations/
    └── benchmarks/
```

*README: "This is a proposed structure and does not represent an implemented repository layout yet."*

## Crate Responsibilities

### `tokenmenoi-core`

- **Modules:** `context/`, `policy/`, `rules/`, `session/`
- **Responsibility:** domain model and decision-making that is independent of any agent. Shared types (**Proposed:** `ContentItem`, `ContentKind`, `PolicyLevel`, `OptimizationResult`, `SessionId`), policy resolution, rule definitions, context management, session state.
- **Hosts:** [TokenMeNoi Core](subsystems/core.md), [Context Engine](subsystems/context-engine.md), [Policy Engine](subsystems/policy-engine.md), [Rule Engine](subsystems/rule-engine.md), [Session Manager](subsystems/session-manager.md).
- **Tech:** Serde, Tracing.

### `tokenmenoi-engine`

- **Modules:** `optimizer/`, `dedup/`, `estimator/`, `output/`
- **Responsibility:** content-transforming and measuring algorithms: the optimizer pipeline steps, deduplication, token estimation, and tool-output reduction.
- **Hosts:** [Deduplication Engine](subsystems/deduplication-engine.md), [Token Estimator](subsystems/token-estimator.md), [Output Engine](subsystems/output-engine.md), optimizer pipeline steps (boundary with Core: [OQ-04](open-questions.md#oq-04)).
- **Tech:** Serde, Tracing.

### `tokenmenoi-adapters`

- **Modules:** `opencode/`, `claude_code/`, `codex/`
- **Responsibility:** agent-specific integration logic that translates each agent's mechanism into the common [adapter interface](../integrations/adapter-interface.md). The custom adapter interface is exported from `lib.rs`.
- **Hosts:** [OpenCode](../integrations/opencode.md), [Claude Code](../integrations/claude-code.md), [Codex CLI](../integrations/codex-cli.md) adapters, and the [custom adapter](../integrations/custom-adapters.md) contract.
- **Tech:** Serde, Tokio, Tracing.

### `tokenmenoi-runtime`

- **Modules:** `api/`, `hooks/`, `ipc/`
- **Responsibility:** the background service process. Tokio runtime, service lifecycle, the Axum local HTTP API, hook entrypoints, and local IPC (named pipes / Unix domain sockets). Wires adapters, core, engine, and storage together.
- **Hosts:** [communication protocol](../integrations/communication-protocol.md), service lifecycle ([Core](subsystems/core.md#service-lifecycle-phase-1)).
- **Tech:** Tokio, Axum, Serde, Tracing.

### `tokenmenoi-storage`

- **Modules:** `database/`, `filesystem/`
- **Responsibility:** persistence. SQLite for sessions, optimization history, and analytics records. Filesystem for configuration and local artifacts. Retention enforcement.
- **Tech:** SQLite via Rusqlite or SQLx (undecided — [OQ-02](open-questions.md#oq-02)), Serde.

### `tokenmenoi-cli`

- **Modules:** `main.rs`
- **Responsibility:** command-line entry point. **Proposed** commands: start/stop/status of the service, configuration validation, reports, data purge.
- **Tech:** Clap, Tokio.

## Dependency Graph (Proposed)

```mermaid
flowchart LR
    cli[tokenmenoi-cli] --> runtime[tokenmenoi-runtime]
    runtime --> adapters[tokenmenoi-adapters]
    runtime --> engine[tokenmenoi-engine]
    runtime --> storage[tokenmenoi-storage]
    adapters --> core[tokenmenoi-core]
    engine --> core
    storage --> core
```

Dependency rules:

1. `tokenmenoi-core` depends on **no** other workspace crate, and never on agent-specific code (Design Philosophy #3, "Independent Core").
2. `tokenmenoi-engine` depends only on `tokenmenoi-core`.
3. Only `tokenmenoi-adapters` contains agent-specific knowledge.
4. Only `tokenmenoi-runtime` opens sockets, pipes, or HTTP listeners.
5. Only `tokenmenoi-storage` touches the database.

These rules keep each subsystem independently testable (Design Philosophy #6).

## Subsystem → Crate Matrix

| Subsystem | Crate | Module |
|---|---|---|
| TokenMeNoi Core | `tokenmenoi-core` (+ `optimizer/` in engine — [OQ-04](open-questions.md#oq-04)) | `lib.rs` |
| Context Engine | `tokenmenoi-core` | `context/` |
| Output Engine | `tokenmenoi-engine` | `output/` |
| Token Estimator | `tokenmenoi-engine` | `estimator/` |
| Deduplication Engine | `tokenmenoi-engine` | `dedup/` |
| Rule Engine | `tokenmenoi-core` | `rules/` |
| Policy Engine | `tokenmenoi-core` | `policy/` |
| Session Manager | `tokenmenoi-core` (persistence via `tokenmenoi-storage`) | `session/` |
| Analytics Engine | **Unassigned** — see [OQ-03](open-questions.md#oq-03) | — |

## Shared Dependencies (Proposed)

| Library | Purpose | Used by |
|---|---|---|
| Tokio | Async runtime | runtime, adapters, cli |
| Serde | Serialization of config, API messages, stored records | all crates |
| Clap | CLI parsing | cli |
| Axum | Local HTTP API | runtime |
| SQLite (Rusqlite or SQLx) | Local database | storage |
| TOML (via Serde) | Configuration files | core (config types), cli, runtime |
| Tracing | Structured logging and diagnostics | all crates |

README: "These are planned implementation choices and may change based on technical evaluation." TokenMeNoi does not depend on an existing AI agent framework or fork an existing token-optimization project.

## Testing Layout

| Kind | Location |
|---|---|
| Unit tests | `#[cfg(test)]` modules in each crate (Rust test framework) |
| Integration tests | workspace `tests/` and `crates/<crate>/tests/` |
| Benchmarks | workspace `benches/` — see [benchmarks](../benchmarks/README.md) |

Mandatory test rules are in [AGENTS.md](../../AGENTS.md) §3.

## Open Questions

- [OQ-02](open-questions.md#oq-02) — Rusqlite or SQLx.
- [OQ-03](open-questions.md#oq-03) — Analytics Engine crate home.
- [OQ-04](open-questions.md#oq-04) — Core vs `optimizer/` pipeline ownership.

## Traceability

| Section in this doc | README section |
|---|---|
| Workspace Layout | [Repository Structure](../../README.md#repository-structure) |
| Crate Responsibilities | [Repository Structure](../../README.md#repository-structure), [Architecture](../../README.md#architecture) |
| Dependency Graph (Proposed) | [Design Philosophy](../../README.md#design-philosophy) #3, #6 |
| Subsystem → Crate Matrix | [Architecture §1–§9](../../README.md#1-tokenmenoi-core), [Repository Structure](../../README.md#repository-structure) |
| Shared Dependencies | [Technology Stack](../../README.md#technology-stack) |
| Testing Layout | [Technology Stack](../../README.md#technology-stack) (Rust Test Framework), [Repository Structure](../../README.md#repository-structure) |
