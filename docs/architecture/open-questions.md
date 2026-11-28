# Open Questions Register

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Maintainers, reviewers, contributors making design decisions  ·  **Roadmap phase(s):** All  ·  **Up:** [Architecture index](README.md)

---

## Purpose

This register lists every decision that [README.md](../../README.md) leaves open, or that the design documents could not settle without inventing facts. Other documents cite entries as `OQ-NN`.

**Rule:** do not depend on an answer to an open question in code or documentation until the entry is resolved. Resolve it in this file in the same pull request that depends on it (see [AGENTS.md](../../AGENTS.md) §4).

## Register

| ID | Question | README basis | Affects | Target phase |
|---|---|---|---|---|
| <a id="oq-01"></a>OQ-01 | Final protocol and transport strategy: HTTP API, local IPC, Windows named pipes, Unix domain sockets — which are primary, and in what combination? | [Communication](../../README.md#communication): "The final protocol and transport strategy will be determined during implementation." | [communication-protocol.md](../integrations/communication-protocol.md), [adapter-interface.md](../integrations/adapter-interface.md), `tokenmenoi-runtime` | Phase 3 |
| <a id="oq-02"></a>OQ-02 | Database access library: Rusqlite or SQLx? | [Technology Stack](../../README.md#technology-stack): "Rusqlite or SQLx" | [workspace-and-crates.md](workspace-and-crates.md), `tokenmenoi-storage` | Phase 1 |
| <a id="oq-03"></a>OQ-03 | Which crate hosts the Analytics Engine? The proposed tree has no `analytics/` module. | [Repository Structure](../../README.md#repository-structure) vs [Analytics Engine](../../README.md#9-analytics-engine) | [analytics-engine.md](subsystems/analytics-engine.md), [workspace-and-crates.md](workspace-and-crates.md) | Phase 1 |
| <a id="oq-04"></a>OQ-04 | Ownership of "optimization pipeline execution": the Core is responsible for it, but `optimizer/` sits in `tokenmenoi-engine`. Where is the boundary? | [TokenMeNoi Core](../../README.md#1-tokenmenoi-core) vs [Repository Structure](../../README.md#repository-structure) | [core.md](subsystems/core.md), [workspace-and-crates.md](workspace-and-crates.md) | Phase 1 |
| <a id="oq-05"></a>OQ-05 | Which model-compatible tokenizers are available to a local Rust service, and what is the fallback when none is? | [Token Estimator](../../README.md#4-token-estimator); [Benchmarking Principles](../../README.md#benchmarking-principles) #2 | [token-estimator.md](subsystems/token-estimator.md), [metrics.md](../benchmarks/metrics.md) | Phase 2 |
| <a id="oq-06"></a>OQ-06 | Scope and method of semantic deduplication, without violating "No Mandatory LLM". | [Deduplication Engine](../../README.md#5-deduplication-engine): "may be explored in later development stages" | [deduplication-engine.md](subsystems/deduplication-engine.md) | Phase 4 or later |
| <a id="oq-07"></a>OQ-07 | OpenCode integration surface: native plugin or another supported interface? Which events and data does it expose? **To verify against OpenCode official documentation.** | [Planned Integrations](../../README.md#planned-integrations) | [opencode.md](../integrations/opencode.md) | Phase 3 |
| <a id="oq-08"></a>OQ-08 | Claude Code hook and integration-mechanism inventory: which lifecycle events exist, and can a hook modify tool output? **To verify against Claude Code official documentation.** | [Planned Integrations](../../README.md#planned-integrations) | [claude-code.md](../integrations/claude-code.md) | Phase 3 |
| <a id="oq-09"></a>OQ-09 | Codex CLI hook and integration-mechanism inventory. **To verify against Codex CLI official documentation.** | [Planned Integrations](../../README.md#planned-integrations) | [codex-cli.md](../integrations/codex-cli.md) | Phase 3 |
| <a id="oq-10"></a>OQ-10 | Local API authentication scheme (for example a per-install token file, OS-level peer credentials on sockets/pipes, or both). | [Security and Privacy](../../README.md#security-and-privacy): "Secure handling of local API authentication." | [security-and-privacy.md](security-and-privacy.md), [communication-protocol.md](../integrations/communication-protocol.md) | Phase 3 |
| <a id="oq-11"></a>OQ-11 | Default data-retention values for sessions and analytics. | [Security and Privacy](../../README.md#security-and-privacy): "configurable data retention" | [configuration.md](configuration.md), [session-manager.md](subsystems/session-manager.md) | Phase 1 |
| <a id="oq-12"></a>OQ-12 | Approach to context relevance analysis that needs no mandatory LLM, and how to evaluate it. | [Development Roadmap](../../README.md#development-roadmap) Phase 4: "Explore context relevance analysis" | [context-engine.md](subsystems/context-engine.md) | Phase 4 |
| <a id="oq-13"></a>OQ-13 | Project license. | [License](../../README.md#license): "has not yet been finalized" | Repository, [CONTRIBUTING / release](../roadmap.md) | Phase 5 |
| <a id="oq-14"></a>OQ-14 | Numeric resource limits and default thresholds (input size, concurrency, queue depth, output-length limits, timeouts). They must come from measurement, not be invented. | [Security and Privacy](../../README.md#security-and-privacy): "Input validation and resource limits"; [Performance and Benchmarking](../../README.md#performance-and-benchmarking) | [configuration.md](configuration.md), [security-and-privacy.md](security-and-privacy.md) | Phase 1–2 |

## Resolving an Entry

1. Open a PR that states the decision, the alternatives considered, and the evidence (benchmarks, platform constraints, official agent documentation).
2. Change the row's *Question* to the decision and add `Resolved in <PR link>`.
3. Update every document listed under *Affects*, removing "see OQ-NN" placeholders.

## Open Questions

This document is the register. All open questions are listed above.

## Traceability

| Section in this doc | README section |
|---|---|
| Register OQ-01 | [Communication](../../README.md#communication) |
| Register OQ-02 | [Technology Stack](../../README.md#technology-stack) |
| Register OQ-03, OQ-04 | [Repository Structure](../../README.md#repository-structure), [Architecture](../../README.md#architecture) |
| Register OQ-05 | [Token Estimator](../../README.md#4-token-estimator), [Benchmarking Principles](../../README.md#benchmarking-principles) |
| Register OQ-06 | [Deduplication Engine](../../README.md#5-deduplication-engine) |
| Register OQ-07–OQ-09 | [Integration Strategy](../../README.md#integration-strategy) |
| Register OQ-10, OQ-11, OQ-14 | [Security and Privacy](../../README.md#security-and-privacy) |
| Register OQ-12 | [Development Roadmap](../../README.md#development-roadmap) |
| Register OQ-13 | [License](../../README.md#license) |
