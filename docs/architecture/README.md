# Architecture

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Architects, core contributors  ·  **Roadmap phase(s):** All  ·  **Up:** [Documentation index](../README.md)

---

## Start Here

| Document | Purpose | Audience | Phase(s) |
|---|---|---|---|
| [overview.md](overview.md) | System context, principles, non-goals, canonical pipeline, subsystem map | Everyone technical | All |
| [workspace-and-crates.md](workspace-and-crates.md) | Rust workspace layout, crate responsibilities, dependency rules | Rust contributors | 1 |
| [configuration.md](configuration.md) | Proposed `config/default.toml` schema and validation | Contributors, users | 1, 2 |
| [security-and-privacy.md](security-and-privacy.md) | Local-first posture, threat model, sensitive output, limits, retention | Security reviewers | 1, 3, 5 |
| [open-questions.md](open-questions.md) | Register of decisions the README leaves open | Maintainers | All |

## Subsystems

| # | Document | Purpose | Phase |
|---|---|---|---|
| 1 | [subsystems/core.md](subsystems/core.md) | Pipeline orchestration, events, service lifecycle, logging | 1 |
| 2 | [subsystems/context-engine.md](subsystems/context-engine.md) | Context prioritization, relevance, handoff preparation | 4 |
| 3 | [subsystems/output-engine.md](subsystems/output-engine.md) | Tool-output reduction per content class | 2 |
| 4 | [subsystems/token-estimator.md](subsystems/token-estimator.md) | Estimated tokens, kept distinct from provider-reported usage | 2 |
| 5 | [subsystems/deduplication-engine.md](subsystems/deduplication-engine.md) | Exact, normalized, and hash-based deduplication | 2 |
| 6 | [subsystems/rule-engine.md](subsystems/rule-engine.md) | Deterministic filtering and preservation rules | 2 |
| 7 | [subsystems/policy-engine.md](subsystems/policy-engine.md) | `Safe` / `Balanced` / `Advanced`, exclusions, protections | 2 |
| 8 | [subsystems/session-manager.md](subsystems/session-manager.md) | Session state without owning agent history; recovery; handoff metadata | 1, 4 |
| 9 | [subsystems/analytics-engine.md](subsystems/analytics-engine.md) | Optimization metrics and reports | 5 |

## Open Questions

See [open-questions.md](open-questions.md).

## Traceability

| Section in this doc | README section |
|---|---|
| Start Here | [Architecture](../../README.md#architecture), [Repository Structure](../../README.md#repository-structure), [Security and Privacy](../../README.md#security-and-privacy) |
| Subsystems | [Architecture §1–§9](../../README.md#1-limitmenoi-core) |
