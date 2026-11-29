<div align="center">

# LimitMeNoi

**Intelligent Token & Context Optimization for AI Coding Agents**

An independent, Rust-powered background service designed to reduce unnecessary token consumption and improve context efficiency across AI coding agents.

*Optimize context. Reduce waste. Build more.*

![Status](https://img.shields.io/badge/status-planning%20%2F%20pre--development-blue)
![Language](https://img.shields.io/badge/language-Rust-orange)
![Architecture](https://img.shields.io/badge/architecture-local--first-success)

</div>

---

## Table of Contents

- [Overview](#overview)
- [The Problem](#the-problem)
- [Project Goals](#project-goals)
- [Architecture](#architecture)
- [Integration Strategy](#integration-strategy)
- [Technology Stack](#technology-stack)
- [Repository Structure](#repository-structure)
- [Development Roadmap](#development-roadmap)
- [Performance and Benchmarking](#performance-and-benchmarking)
- [Security and Privacy](#security-and-privacy)
- [Design Philosophy](#design-philosophy)
- [Contributing](#contributing)
- [Project Status](#project-status)
- [License](#license)
- [Vision](#vision)

---

## Overview

**LimitMeNoi** is an open-source project focused on making AI-assisted software development more efficient by reducing unnecessary token consumption.

Modern AI coding agents process large amounts of information, including terminal outputs, command results, file contents, conversation history, and contextual data. Much of this information can be repetitive, irrelevant, or unnecessarily verbose.

LimitMeNoi aims to address this problem through an independent optimization engine built entirely in Rust. Rather than replacing existing AI coding agents or introducing another AI orchestration framework, LimitMeNoi is designed to operate as a **Standalone Background Service** that integrates seamlessly with different coding agents.

Its primary goal is to help developers use AI coding tools more efficiently without compromising the accuracy or reliability of their development workflows.

> **Project Status: Planning / Pre-development**  
> LimitMeNoi is currently in the architecture and design stage. Implementation, integrations, and performance benchmarks have not yet been completed.

---

## The Problem

AI coding agents have become essential tools for modern software development. However, their effectiveness comes with several challenges:

- **Excessive Context Consumption:** Large amounts of information are repeatedly passed into model context.
- **Verbose Tool Outputs:** Terminal commands, test results, and diagnostic logs can generate unnecessary content.
- **Redundant Information:** Similar or identical information may appear multiple times during a development session.
- **Context Inefficiency:** Important information can become harder to identify as conversations grow.
- **Limited Visibility:** Developers may not have a clear understanding of where token consumption originates.
- **Increasing Usage Costs:** Unnecessary token consumption can increase the cost of AI-assisted development.

Existing solutions often focus on individual tools or specific coding-agent environments. LimitMeNoi aims to provide an independent optimization layer that can work across different AI coding agents.

---

## Project Goals

LimitMeNoi is designed around the following principles:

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

### What LimitMeNoi Is Not

LimitMeNoi is **not** intended to be:

- A replacement for AI coding agents.
- A model provider or LLM hosting platform.
- A mandatory API gateway.
- A multi-agent orchestration framework.
- A service that blindly deletes conversation history.
- A system that guarantees a fixed percentage of token savings.

Its purpose is to optimize the information flowing through AI coding workflows.

---

## Architecture

LimitMeNoi will use a modular architecture with a standalone background service at its core.

```text
                 AI CODING AGENTS
    ┌─────────────┬─────────────┬─────────────┐
    │  OpenCode   │  Codex CLI  │ Claude Code │
    └─────────────┴──────┬──────┴─────────────┘
                         │
                         ▼
               LIMITMENOI INTERFACE
            ┌─────────────────────────┐
            │     Agent Adapters      │
            │     Local API           │
            │     Hooks / IPC         │
            └────────────┬────────────┘
                         │
                         ▼
                  LIMITMENOI CORE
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

The architecture is designed to separate the optimization engine from agent-specific integration logic. This allows the core system to evolve independently while new adapters provide compatibility with additional coding agents.

### 1. LimitMeNoi Core

The Core is responsible for coordinating optimization operations, managing policies, and processing incoming data.

- Optimization pipeline execution.
- Context management.
- Rule evaluation.
- Session coordination.
- Policy enforcement.
- Internal event management.

### 2. Context Engine

The Context Engine manages contextual information associated with coding sessions. It prioritizes correctness over aggressive reduction.

- Context inspection and prioritization.
- Relevance-based filtering.
- Context deduplication.
- Context handoff preparation.
- Preservation of important technical information.

### 3. Output Engine

The Output Engine focuses on reducing unnecessary information generated by development tools while preserving useful details.

- Terminal output and repeated command output.
- Build logs and diagnostic messages.
- Test results.
- Search results.

### 4. Token Estimator

The Token Estimator provides an approximate measurement of token consumption. Token estimates are clearly distinguished from actual provider-reported usage.

- Estimate input and output token usage.
- Compare optimized and original content.
- Track token consumption by session.
- Support model-specific tokenization strategies.

### 5. Deduplication Engine

The Deduplication Engine identifies redundant information before it reaches an AI coding agent. Semantic deduplication may be explored in later development stages.

- Exact duplicate detection.
- Normalized content comparison.
- Hash-based identification.
- Repeated log and similar output detection.

### 6. Rule Engine

The Rule Engine defines deterministic rules for how information should be processed.

- Remove repeated lines and collapse duplicate diagnostic messages.
- Limit excessive command output.
- Preserve error messages and relevant file paths.
- Retain important test failure details.

### 7. Policy Engine

The Policy Engine controls the level of optimization and allows users to define exclusions and protected information.

| Level | Behavior |
|---|---|
| **Safe** | Only remove clearly redundant information. |
| **Balanced** | Apply controlled filtering and output reduction. |
| **Advanced** | Apply more aggressive context optimization under user-defined policies. |

### 8. Session Manager

The Session Manager maintains optimization-related session state without assuming ownership or direct modification of an agent's complete internal conversation history.

- Session identification and metadata.
- Context tracking and optimization history.
- Session recovery and context handoff metadata.

### 9. Analytics Engine

The Analytics Engine provides visibility into optimization performance.

- Original vs. optimized content size.
- Estimated tokens before and after optimization.
- Reduction ratio.
- Processing latency and optimization operation counts.

---

## Integration Strategy

LimitMeNoi is designed as an independent background service rather than an extension tied to one coding agent. The integration layer will provide adapters for supported environments.

### Planned Integrations

| Agent | Integration Direction |
|---|---|
| **OpenCode** | Native plugin or supported integration interface |
| **Claude Code** | Hooks and supported integration mechanisms |
| **Codex CLI** | Supported hooks and integration mechanisms |
| **Other Agents** | Custom adapter interface |

Integration capabilities will depend on the interfaces exposed by each agent. Because not every agent provides access to the same internal context or lifecycle events, LimitMeNoi uses agent-specific adapters rather than assuming universal compatibility.

### Communication

The service is expected to support local communication mechanisms such as:

- HTTP API
- Local IPC
- Operating-system-specific named pipes
- Unix domain sockets

The final protocol and transport strategy will be determined during implementation.

---

## Technology Stack

LimitMeNoi will primarily be developed using Rust.

| Component | Planned Technology |
|---|---|
| **Core Language** | Rust |
| **Async Runtime** | Tokio |
| **Serialization** | Serde |
| **CLI** | Clap |
| **Local API** | Axum |
| **Database** | SQLite |
| **Database Access** | Rusqlite |
| **Configuration** | TOML |
| **Logging** | Tracing |
| **Testing** | Rust Test Framework |
| **Communication** | HTTP / Local IPC |

These are planned implementation choices and may change based on technical evaluation. LimitMeNoi will avoid depending on an existing AI agent framework or forking an existing token optimization project, though foundational libraries may be used where appropriate.

---

## Repository Structure

The proposed repository structure follows a modular Rust workspace design:

```text
LimitMeNoi/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── CONTRIBUTING.md
├── SECURITY.md
├── config/
│   └── default.toml
├── crates/
│   ├── limitmenoi-core/
│   │   ├── src/
│   │   │   ├── analytics/
│   │   │   ├── config/
│   │   │   ├── context/
│   │   │   ├── policy/
│   │   │   ├── rules/
│   │   │   ├── session/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── limitmenoi-engine/
│   │   ├── src/
│   │   │   ├── optimizer/
│   │   │   ├── dedup/
│   │   │   ├── estimator/
│   │   │   ├── output/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── limitmenoi-adapters/
│   │   ├── src/
│   │   │   ├── opencode/
│   │   │   ├── claude_code/
│   │   │   ├── codex/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── limitmenoi-runtime/
│   │   ├── src/
│   │   │   ├── api/
│   │   │   ├── hooks/
│   │   │   ├── ipc/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   ├── limitmenoi-storage/
│   │   ├── src/
│   │   │   ├── database/
│   │   │   ├── filesystem/
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   └── limitmenoi-cli/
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

*Note: This is a proposed structure and does not represent an implemented repository layout yet.*

---

## Development Roadmap

LimitMeNoi will be developed incrementally, prioritizing a reliable optimization core before expanding integrations. All roadmap items are currently planned and have not yet been completed.

### Phase 1 — Foundation
- [ ] Initialize Rust workspace and establish core module boundaries
- [ ] Implement configuration management
- [ ] Implement background service lifecycle
- [ ] Implement local storage and session management
- [ ] Establish logging and error handling

### Phase 2 — Optimization Engine
- [ ] Implement output filtering and duplicate detection
- [ ] Implement token estimation
- [ ] Implement configurable optimization rules and policies
- [ ] Establish baseline performance benchmarks

### Phase 3 — Agent Integration
- [ ] Define the adapter interface
- [ ] Implement OpenCode, Claude Code, and Codex CLI integrations
- [ ] Establish local API and IPC protocols
- [ ] Test integration reliability

### Phase 4 — Context Intelligence
- [ ] Implement context prioritization and protection
- [ ] Explore context relevance analysis
- [ ] Implement context handoff
- [ ] Evaluate adaptive optimization strategies

### Phase 5 — Analytics and Release
- [ ] Implement token usage analytics and optimization reports
- [ ] Publish reproducible benchmarks
- [ ] Optimize runtime performance
- [ ] Improve Windows and Linux support
- [ ] Prepare the first stable release

---

## Performance and Benchmarking

Performance and optimization quality are core development priorities. LimitMeNoi will use reproducible benchmarks to evaluate both efficiency and correctness.

### Planned Measurements

| Metric | Purpose |
|---|---|
| **Token Reduction** | Measure estimated token savings. |
| **Processing Latency** | Measure optimization overhead. |
| **Memory Usage** | Evaluate background service resource consumption. |
| **CPU Usage** | Evaluate processing efficiency. |
| **Output Fidelity** | Ensure important information is preserved. |
| **Integration Reliability** | Measure adapter stability. |

### Benchmarking Principles

1. Compare original and optimized content using the same test inputs.
2. Use model-compatible tokenizers where available.
3. Separate estimated token savings from actual provider usage.
4. Measure optimization latency independently.
5. Verify that important errors and technical details remain intact.
6. Publish benchmark methodology and test datasets where possible.

LimitMeNoi will not claim specific token savings until reproducible measurements are available.

---

## Security and Privacy

LimitMeNoi is intended to operate locally by default.

- No mandatory cloud processing or external LLM API calls.
- Local-only service communication by default (no network-accessible API without explicit user configuration).
- Explicit control over stored session information and configurable data retention.
- Protection of sensitive command output (excluded from analytics and diagnostic logs by default).
- Secure handling of local API authentication.
- Input validation and resource limits.

---

## Design Philosophy

1. **Optimization Without Dependency:** Basic optimization should work without requiring additional LLM calls or external services.
2. **Preserve Information Integrity:** Reducing token consumption must never take priority over preserving essential technical information.
3. **Independent Core:** The optimization engine should remain independent of any particular AI coding agent.
4. **Transparent Measurements:** Optimization results should be measurable, reproducible, and understandable.
5. **Minimal Runtime Overhead:** A background service should not introduce unnecessary resource consumption into the development environment.
6. **Modular Engineering:** Each subsystem should have a clearly defined responsibility and independently testable behavior.

---

## Contributing

LimitMeNoi is intended to be developed as an open-source project. Contributions may include:

- Rust development and optimization algorithms
- Architecture and security reviews
- Agent integration adapters
- Performance benchmarking
- Testing and documentation

As the project is currently in the planning stage, contribution guidelines and development workflows will be expanded as implementation progresses. Please open an issue to discuss significant architectural changes before submitting a large implementation.

---

## Project Status

**Current Stage:** Planning / Pre-development

LimitMeNoi is currently focused on architecture design, technical specifications, and implementation planning. There are currently no published performance benchmarks, production releases, or verified usage statistics. The roadmap represents intended development goals rather than completed capabilities.

---

## License

The project license has not yet been finalized. A suitable open-source license will be selected before the first public implementation release.

---

## Vision

LimitMeNoi aims to make AI-assisted software development more efficient by addressing unnecessary token consumption at the infrastructure level. Instead of asking developers to change how they work, LimitMeNoi aims to improve how information is processed and delivered within their existing AI coding workflows.

*Less waste. Better context. More efficient development.*

---

<div align="center">
  <strong>LimitMeNoi</strong><br/>
  <em>Optimize context. Reduce waste. Build more.</em>
</div>
