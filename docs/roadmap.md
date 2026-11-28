# Roadmap → Specification Map

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../README.md).

**Audience:** Maintainers, contributors, planners  ·  **Roadmap phase(s):** 1–5  ·  **Up:** [Documentation index](README.md)

---

README: "TokenMeNoi will be developed incrementally, prioritizing a reliable optimization core before expanding integrations. All roadmap items are currently planned and have not yet been completed."

Every checklist item below is copied verbatim from the README and is **unchecked**. Under each item are the specifications that define it.

## Phase 1 — Foundation

- [ ] Initialize Rust workspace and establish core module boundaries
  - [workspace-and-crates.md](architecture/workspace-and-crates.md); decisions [OQ-02](architecture/open-questions.md#oq-02), [OQ-03](architecture/open-questions.md#oq-03), [OQ-04](architecture/open-questions.md#oq-04)
- [ ] Implement configuration management
  - [configuration.md](architecture/configuration.md)
- [ ] Implement background service lifecycle
  - [core.md — Service Lifecycle](architecture/subsystems/core.md#service-lifecycle-phase-1)
- [ ] Implement local storage and session management
  - [session-manager.md](architecture/subsystems/session-manager.md), [security-and-privacy.md — Data Retention](architecture/security-and-privacy.md#data-retention--user-control); decision [OQ-11](architecture/open-questions.md#oq-11)
- [ ] Establish logging and error handling
  - [core.md — Logging & Error Handling](architecture/subsystems/core.md#logging--error-handling-phase-1), [security-and-privacy.md — Sensitive Output Handling](architecture/security-and-privacy.md#sensitive-output-handling)

## Phase 2 — Optimization Engine

- [ ] Implement output filtering and duplicate detection
  - [output-engine.md](architecture/subsystems/output-engine.md), [deduplication-engine.md](architecture/subsystems/deduplication-engine.md), [rule-engine.md](architecture/subsystems/rule-engine.md)
- [ ] Implement token estimation
  - [token-estimator.md](architecture/subsystems/token-estimator.md); decision [OQ-05](architecture/open-questions.md#oq-05)
- [ ] Implement configurable optimization rules and policies
  - [rule-engine.md](architecture/subsystems/rule-engine.md), [policy-engine.md](architecture/subsystems/policy-engine.md), [configuration.md](architecture/configuration.md)
- [ ] Establish baseline performance benchmarks
  - [methodology.md — Baseline](benchmarks/methodology.md#baseline-phase-2), [metrics.md](benchmarks/metrics.md), [datasets.md](benchmarks/datasets.md); decision [OQ-14](architecture/open-questions.md#oq-14)

## Phase 3 — Agent Integration

- [ ] Define the adapter interface
  - [adapter-interface.md](integrations/adapter-interface.md), [custom-adapters.md](integrations/custom-adapters.md)
- [ ] Implement OpenCode, Claude Code, and Codex CLI integrations
  - [opencode.md](integrations/opencode.md), [claude-code.md](integrations/claude-code.md), [codex-cli.md](integrations/codex-cli.md); decisions [OQ-07](architecture/open-questions.md#oq-07), [OQ-08](architecture/open-questions.md#oq-08), [OQ-09](architecture/open-questions.md#oq-09)
- [ ] Establish local API and IPC protocols
  - [communication-protocol.md](integrations/communication-protocol.md); decisions [OQ-01](architecture/open-questions.md#oq-01), [OQ-10](architecture/open-questions.md#oq-10)
- [ ] Test integration reliability
  - [metrics.md — Integration Reliability](benchmarks/metrics.md#integration-reliability), [adapter-interface.md — Testing an Adapter](integrations/adapter-interface.md#testing-an-adapter)

## Phase 4 — Context Intelligence

- [ ] Implement context prioritization and protection
  - [context-engine.md](architecture/subsystems/context-engine.md), [policy-engine.md](architecture/subsystems/policy-engine.md)
- [ ] Explore context relevance analysis
  - [context-engine.md — Relevance-based filtering](architecture/subsystems/context-engine.md#relevance-based-filtering); decisions [OQ-12](architecture/open-questions.md#oq-12), [OQ-06](architecture/open-questions.md#oq-06)
- [ ] Implement context handoff
  - [context-engine.md](architecture/subsystems/context-engine.md#context-handoff-preparation), [session-manager.md — Context Handoff Metadata](architecture/subsystems/session-manager.md#context-handoff-metadata)
- [ ] Evaluate adaptive optimization strategies
  - [context-engine.md](architecture/subsystems/context-engine.md), [metrics.md](benchmarks/metrics.md) (evaluation must pass Output Fidelity)

## Phase 5 — Analytics and Release

- [ ] Implement token usage analytics and optimization reports
  - [analytics-engine.md](architecture/subsystems/analytics-engine.md); decision [OQ-03](architecture/open-questions.md#oq-03)
- [ ] Publish reproducible benchmarks
  - [methodology.md](benchmarks/methodology.md), [datasets.md](benchmarks/datasets.md#publication)
- [ ] Optimize runtime performance
  - [metrics.md](benchmarks/metrics.md) (Processing Latency, Memory Usage, CPU Usage)
- [ ] Improve Windows and Linux support
  - [communication-protocol.md — Platform Support](integrations/communication-protocol.md#platform-support)
- [ ] Prepare the first stable release
  - [security-and-privacy.md](architecture/security-and-privacy.md) (SECURITY.md before release); decision [OQ-13](architecture/open-questions.md#oq-13) (license)

## Document → Phase

| Document | Phase(s) |
|---|---|
| [architecture/overview.md](architecture/overview.md) | All |
| [architecture/open-questions.md](architecture/open-questions.md) | All |
| [architecture/workspace-and-crates.md](architecture/workspace-and-crates.md) | 1 |
| [architecture/configuration.md](architecture/configuration.md) | 1, 2 |
| [architecture/security-and-privacy.md](architecture/security-and-privacy.md) | 1, 3, 5 |
| [subsystems/core.md](architecture/subsystems/core.md) | 1 |
| [subsystems/session-manager.md](architecture/subsystems/session-manager.md) | 1, 4 |
| [subsystems/output-engine.md](architecture/subsystems/output-engine.md) | 2 |
| [subsystems/deduplication-engine.md](architecture/subsystems/deduplication-engine.md) | 2 |
| [subsystems/token-estimator.md](architecture/subsystems/token-estimator.md) | 2 |
| [subsystems/rule-engine.md](architecture/subsystems/rule-engine.md) | 2 |
| [subsystems/policy-engine.md](architecture/subsystems/policy-engine.md) | 2, 4 |
| [subsystems/context-engine.md](architecture/subsystems/context-engine.md) | 4 |
| [subsystems/analytics-engine.md](architecture/subsystems/analytics-engine.md) | 5 |
| [integrations/adapter-interface.md](integrations/adapter-interface.md) | 3 |
| [integrations/communication-protocol.md](integrations/communication-protocol.md) | 3, 5 |
| [integrations/opencode.md](integrations/opencode.md) | 3 |
| [integrations/claude-code.md](integrations/claude-code.md) | 3 |
| [integrations/codex-cli.md](integrations/codex-cli.md) | 3 |
| [integrations/custom-adapters.md](integrations/custom-adapters.md) | 3 |
| [benchmarks/methodology.md](benchmarks/methodology.md) | 2, 5 |
| [benchmarks/metrics.md](benchmarks/metrics.md) | 2, 3, 5 |
| [benchmarks/datasets.md](benchmarks/datasets.md) | 2, 5 |

## Open Questions

Each phase lists the `OQ-NN` decisions it must resolve. See [open-questions.md](architecture/open-questions.md).

## Traceability

| Section in this doc | README section |
|---|---|
| Phase 1–5 checklists | [Development Roadmap](../README.md#development-roadmap) (verbatim) |
| Document → Phase | [Development Roadmap](../README.md#development-roadmap), [Repository Structure](../README.md#repository-structure) |
