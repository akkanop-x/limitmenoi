# Architecture Overview

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Everyone technical — architects, contributors, adapter authors, reviewers  ·  **Roadmap phase(s):** All  ·  **Up:** [Architecture index](README.md)

---

## Purpose & Scope

TokenMeNoi is an open-source optimization engine, built entirely in Rust, that reduces unnecessary token consumption in AI-assisted software development. It operates as a **Standalone Background Service** that integrates with different AI coding agents. It does not replace them and it is not another AI orchestration framework.

The service optimizes the information that flows through AI coding workflows: terminal outputs, command results, file contents, conversation-related context, and other contextual data. Its primary goal is efficiency **without compromising the accuracy or reliability** of development workflows.

This document is the entry point to the architecture. It describes the system context, the canonical optimization pipeline, and how the nine subsystems relate. Each subsystem has its own specification under [subsystems/](README.md#subsystems).

## Problem Statement

From README "The Problem":

| Problem | Architectural response |
|---|---|
| **Excessive Context Consumption** — large amounts of information are repeatedly passed into model context. | [Context Engine](subsystems/context-engine.md), [Deduplication Engine](subsystems/deduplication-engine.md) |
| **Verbose Tool Outputs** — terminal commands, test results, and diagnostic logs generate unnecessary content. | [Output Engine](subsystems/output-engine.md), [Rule Engine](subsystems/rule-engine.md) |
| **Redundant Information** — similar or identical information appears multiple times in a session. | [Deduplication Engine](subsystems/deduplication-engine.md) |
| **Context Inefficiency** — important information becomes harder to identify as conversations grow. | [Context Engine](subsystems/context-engine.md), [Session Manager](subsystems/session-manager.md) |
| **Limited Visibility** — developers do not know where token consumption originates. | [Token Estimator](subsystems/token-estimator.md), [Analytics Engine](subsystems/analytics-engine.md) |
| **Increasing Usage Costs** — unnecessary tokens increase cost. | The whole pipeline, measured by [Analytics](subsystems/analytics-engine.md) and [benchmarks](../benchmarks/README.md) |

## Design Principles

The eight project principles (README "Project Goals"), verbatim:

| Principle | Description |
|---|---|
| **Agent Agnostic** | Support multiple AI coding agents without depending on one specific platform. |
| **Local First** | Process optimization tasks locally whenever possible. |
| **Lightweight** | Minimize CPU, memory, and runtime overhead. |
| **Rust Native** | Build the core system using Rust. |
| **No Mandatory LLM** | Perform basic optimization without requiring additional LLM API calls. |
| **Policy Driven** | Allow users to control optimization behavior and safety levels. |
| **Measurable** | Provide metrics to evaluate token reduction and optimization quality. |
| **Extensible** | Allow new integrations and optimization modules to be added independently. |

The six items of the README "Design Philosophy" govern every trade-off in these documents:

1. **Optimization Without Dependency** — basic optimization works without additional LLM calls or external services.
2. **Preserve Information Integrity** — reducing token consumption never takes priority over preserving essential technical information.
3. **Independent Core** — the optimization engine stays independent of any particular AI coding agent.
4. **Transparent Measurements** — results are measurable, reproducible, and understandable.
5. **Minimal Runtime Overhead** — the background service does not introduce unnecessary resource consumption.
6. **Modular Engineering** — each subsystem has a clearly defined responsibility and independently testable behavior.

## Non-Goals

TokenMeNoi is **not** intended to be (README "What TokenMeNoi Is Not"):

| Non-goal | Design consequence |
|---|---|
| A replacement for AI coding agents. | TokenMeNoi only sits beside agents through adapters. It never drives the agent's reasoning or tool selection. |
| A model provider or LLM hosting platform. | No model weights, inference runtime, or completion API exist anywhere in the design. |
| A mandatory API gateway. | Agents are never required to route model traffic through TokenMeNoi. If the service is absent or fails, the agent works as before (fail-open). |
| A multi-agent orchestration framework. | There is no scheduling, delegation, or coordination between agents. |
| A service that blindly deletes conversation history. | The [Session Manager](subsystems/session-manager.md) never takes ownership of, or directly modifies, an agent's complete internal conversation history. Reductions are rule-based, policy-bounded, and reversible at the source. |
| A system that guarantees a fixed percentage of token savings. | Every document reports savings only as measured, labelled estimates. No target figures are published. |

## System Context Diagram

The README architecture diagram, reproduced exactly:

```text
                 AI CODING AGENTS
    ┌─────────────┬─────────────┬─────────────┐
    │  OpenCode   │  Codex CLI  │ Claude Code │
    └─────────────┴──────┬──────┴─────────────┘
                         │
                         ▼
               TOKENMENOI INTERFACE
            ┌─────────────────────────┐
            │     Agent Adapters      │
            │     Local API           │
            │     Hooks / IPC         │
            └────────────┬────────────┘
                         │
                         ▼
                  TOKENMENOI CORE
            ┌─────────────────────────┐
            │     Context Engine      │
            │     Output Engine       │
            │     Rule Engine         │
            │     Policy Engine       │
            │     Deduplication       │
            │     Token Estimator     │
            │     Session Manager     │
            │     Analytics Engine    │
            └────────────┬────────────┘
                         │
                         ▼
                 STORAGE & RUNTIME
            ┌─────────────────────────┐
            │     SQLite              │
            │     Filesystem          │
            │     Local IPC           │
            └─────────────────────────┘
```

The same four layers as a Mermaid diagram:

```mermaid
flowchart TD
    subgraph Agents["AI Coding Agents"]
        OC[OpenCode]
        CX[Codex CLI]
        CC[Claude Code]
        OT[Other agents]
    end
    subgraph Interface["TokenMeNoi Interface"]
        AD[Agent Adapters]
        API[Local API]
        HK[Hooks / IPC]
    end
    subgraph Core["TokenMeNoi Core"]
        CE[Context Engine]
        OE[Output Engine]
        RE[Rule Engine]
        PE[Policy Engine]
        DE[Deduplication]
        TE[Token Estimator]
        SM[Session Manager]
        AE[Analytics Engine]
    end
    subgraph Storage["Storage & Runtime"]
        DB[(SQLite)]
        FS[Filesystem]
        IPC[Local IPC]
    end
    Agents --> Interface --> Core --> Storage
```

The architecture separates the optimization engine from agent-specific integration logic. The core can evolve independently, and new adapters add compatibility with more coding agents (README "Architecture").

## Data Flow (Proposed)

**Proposed:** one optimization request passes through these canonical stages. Every other document uses these stage names.

| # | Stage | Owner |
|---|---|---|
| 1 | **Adapter Ingress** — the agent integration delivers content (for example a tool output) | [Adapter](../integrations/adapter-interface.md) / runtime |
| 2 | **Session Resolve** — find or create the TokenMeNoi session record | [Session Manager](subsystems/session-manager.md) |
| 3 | **Policy Resolve** — determine the level (`Safe` / `Balanced` / `Advanced`), exclusions, and protections, including running the Rule Engine's protection rules on the original text so that every later stage receives the protected spans | [Policy Engine](subsystems/policy-engine.md), [Rule Engine](subsystems/rule-engine.md) |
| 4 | **Token Estimate (original)** | [Token Estimator](subsystems/token-estimator.md) |
| 5 | **Dedup** — exact, normalized, and hash-based duplicate detection | [Deduplication Engine](subsystems/deduplication-engine.md) |
| 6 | **Rule/Output Filtering** — deterministic rules per content class | [Rule Engine](subsystems/rule-engine.md), [Output Engine](subsystems/output-engine.md) |
| 7 | **Context Prioritization** — relevance and protection of technical information | [Context Engine](subsystems/context-engine.md) |
| 8 | **Token Estimate (optimized)** | [Token Estimator](subsystems/token-estimator.md) |
| 9 | **Analytics Record** — sizes, estimated tokens, latency, operations | [Analytics Engine](subsystems/analytics-engine.md) |
| 10 | **Adapter Egress** — optimized (or original) content returned to the agent | Adapter / runtime |

The [Core](subsystems/core.md) orchestrates the stages. A stage may be a no-op for a given content kind or policy level.

```mermaid
sequenceDiagram
    participant Agent as AI Coding Agent
    participant Adapter as Agent Adapter
    participant Core as TokenMeNoi Core
    participant Store as Storage (SQLite / FS)
    Agent->>Adapter: tool output / context (agent-specific mechanism)
    Adapter->>Core: Adapter Ingress (ContentItem)
    Core->>Store: Session Resolve
    Core->>Core: Policy Resolve
    Core->>Core: Token Estimate (original)
    Core->>Core: Dedup → Rule/Output Filtering → Context Prioritization
    Core->>Core: Token Estimate (optimized)
    Core->>Store: Analytics Record (sensitive output excluded)
    alt optimization succeeded
        Core-->>Adapter: optimized content + applied operations
    else any error or timeout
        Core-->>Adapter: original content, unchanged (fail-open)
    end
    Adapter-->>Agent: Adapter Egress
```

**Fail-open invariant:** the agent always receives either correctly optimized content or the original content. An internal failure never blocks or corrupts the agent's workflow. This follows from "not a mandatory API gateway" and "Preserve Information Integrity".

## Subsystem Map

| # | Subsystem | Responsibility (README) | Spec |
|---|---|---|---|
| 1 | TokenMeNoi Core | Coordinates optimization operations, manages policies, processes incoming data. | [core.md](subsystems/core.md) |
| 2 | Context Engine | Manages contextual information; prioritizes correctness over aggressive reduction. | [context-engine.md](subsystems/context-engine.md) |
| 3 | Output Engine | Reduces unnecessary information generated by development tools while preserving useful details. | [output-engine.md](subsystems/output-engine.md) |
| 4 | Token Estimator | Approximate measurement of token consumption, distinguished from provider-reported usage. | [token-estimator.md](subsystems/token-estimator.md) |
| 5 | Deduplication Engine | Identifies redundant information before it reaches an AI coding agent. | [deduplication-engine.md](subsystems/deduplication-engine.md) |
| 6 | Rule Engine | Deterministic rules for how information is processed. | [rule-engine.md](subsystems/rule-engine.md) |
| 7 | Policy Engine | Controls the optimization level; user exclusions and protected information. | [policy-engine.md](subsystems/policy-engine.md) |
| 8 | Session Manager | Optimization-related session state, without owning agent conversation history. | [session-manager.md](subsystems/session-manager.md) |
| 9 | Analytics Engine | Visibility into optimization performance. | [analytics-engine.md](subsystems/analytics-engine.md) |

## Cross-Cutting Concerns

- **Crate boundaries:** [workspace-and-crates.md](workspace-and-crates.md)
- **Configuration (`config/default.toml`):** [configuration.md](configuration.md)
- **Security & privacy:** [security-and-privacy.md](security-and-privacy.md)
- **Integrations & transport:** [../integrations/README.md](../integrations/README.md)
- **Measurement:** [../benchmarks/README.md](../benchmarks/README.md)
- **Unresolved decisions:** [open-questions.md](open-questions.md)

## Open Questions

None specific to this overview. All architecture-level open questions are tracked in [open-questions.md](open-questions.md), notably [OQ-01](open-questions.md#oq-01) (transport), [OQ-03](open-questions.md#oq-03) (Analytics crate home), and [OQ-04](open-questions.md#oq-04) (pipeline ownership).

## Traceability

| Section in this doc | README section |
|---|---|
| Purpose & Scope | [Overview](../../README.md#overview), [Vision](../../README.md#vision) |
| Problem Statement | [The Problem](../../README.md#the-problem) |
| Design Principles | [Project Goals](../../README.md#project-goals), [Design Philosophy](../../README.md#design-philosophy) |
| Non-Goals | [What TokenMeNoi Is Not](../../README.md#what-tokenmenoi-is-not) |
| System Context Diagram | [Architecture](../../README.md#architecture) |
| Data Flow (Proposed) | [Architecture](../../README.md#architecture) (subsystems 1–9); stage order is Proposed |
| Subsystem Map | [Architecture §1–§9](../../README.md#1-tokenmenoi-core) |
| Cross-Cutting Concerns | [Repository Structure](../../README.md#repository-structure), [Security and Privacy](../../README.md#security-and-privacy) |
