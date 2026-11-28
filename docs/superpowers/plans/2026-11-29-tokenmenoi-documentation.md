# TokenMeNoi Technical Documentation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Produce a complete, README-grounded design documentation set under `docs/` (architecture, integrations, benchmarks, index and roadmap) for TokenMeNoi, which is in Planning / Pre-development.

**Architecture:** 28 Markdown files in the three directories the README's repository tree already defines (`docs/architecture/`, `docs/integrations/`, `docs/benchmarks/`), plus `docs/README.md` (index) and `docs/roadmap.md`. Every file uses one shared template (status banner, body, Open Questions, Traceability table) so each claim can be traced to a README section. Content the README does not state is labelled **Proposed** or moved to `docs/architecture/open-questions.md`.

**Tech Stack:** Markdown (GitHub-flavored), ASCII and Mermaid diagrams, illustrative Rust snippets. Verification uses Git Bash `grep`/`find`.

**Spec:** `README.md` (repository root). It is the single source of truth. Executors read it in full before any task.

## Global Constraints

Every task's requirements include all of these:

- **Status banner.** Line 3 of every doc (after the H1 and a blank line) is exactly:
  `> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](<relative path>/README.md).`
- **Traceability.** Every doc ends with `## Traceability`: a table `| Section in this doc | README section |` where the README sections are anchors such as `README.md#7-policy-engine`.
- **Open Questions.** Every doc has `## Open Questions` (it may say "None beyond [open-questions.md](...)"). Every decision the README leaves open goes here and is mirrored in `docs/architecture/open-questions.md`.
- **Labelling.** Any design detail not stated in the README (type names, config keys, endpoints, message shapes) is prefixed **Proposed:** or sits under a heading containing "(Proposed)". Rust snippets begin with `// Illustrative only — not a committed API.`
- **No fabricated numbers.** No token-savings percentages, latency/memory/CPU targets, benchmark results, or usage statistics. Result tables are empty templates headed "No results yet". Quote the README: "TokenMeNoi will not claim specific token savings until reproducible measurements are available."
- **Tokens.** Always distinguish *estimated tokens* (Token Estimator) from *provider-reported tokens*. Never sum or compare the two without labelling.
- **Non-goals hold everywhere** (README "What TokenMeNoi Is Not"): no replacing agents, no model hosting, no mandatory API gateway, no multi-agent orchestration, no blind deletion of conversation history, no guaranteed savings percentage.
- **No mandatory LLM.** No design may require an LLM or external API call. Semantic deduplication appears only as "may be explored in later development stages".
- **Local-first defaults.** Local-only communication by default. A network-accessible API only with explicit user configuration. Sensitive command output is excluded from analytics and diagnostic logs by default.
- **Tech stack.** Only README-listed technologies: Rust, Tokio, Serde, Clap, Axum, SQLite, "Rusqlite or SQLx" (undecided, never pick one), TOML, Tracing, Rust test framework, HTTP / Local IPC (named pipes, Unix domain sockets). The final transport "will be determined during implementation".
- **Policy levels.** Use exactly `Safe`, `Balanced`, `Advanced` with the README's one-line definitions quoted verbatim.
- **Agents.** OpenCode = "Native plugin or supported integration interface". Claude Code = "Hooks and supported integration mechanisms". Codex CLI = "Supported hooks and integration mechanisms". Other = "Custom adapter interface". Agent-specific hook or event names are not stated as fact. They are listed as "to verify against <agent> official documentation" in Open Questions.
- **Links.** Relative links only. Each doc links to at least its parent index and the subsystems it references.
- **Language.** English, present tense for design intent ("The Rule Engine preserves…"), future/conditional for roadmap ("will", "planned").
- **Git.** Do not commit unless the user approves. If committing, create branch `docs/initial-design-docs` first (the current branch is `main`).

### Shared doc template

Each doc follows this outline. Subsystem docs use the extended body in Task 3.

```markdown
# <Title>

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** <who>  ·  **Roadmap phase(s):** <Phase N — Name>  ·  **Up:** [<parent index>](...)

<body sections>

## Open Questions
## Traceability
| Section in this doc | README section |
```

### Verification commands (used by every task; run from repo root in Git Bash)

```bash
# V1 — status banner present (prints offending files; expect no output)
find docs -name '*.md' -not -path 'docs/superpowers/*' | xargs grep -L 'Status: Design specification — Planning / Pre-development'
# V2 — required closing sections (expect no output)
find docs -name '*.md' -not -path 'docs/superpowers/*' | xargs grep -L '^## Traceability'
find docs -name '*.md' -not -path 'docs/superpowers/*' | xargs grep -L '^## Open Questions'
# V3 — no percentages / fabricated figures (expect no output)
grep -rnE '[0-9]+(\.[0-9]+)? ?%|[0-9]+ ?(ms|MB|KB|GB)\b' docs --include=*.md --exclude-dir=superpowers
# V4 — no forbidden-commitment phrasing (expect no output)
grep -rniE 'guarantee[sd]? (a |an )?(reduction|saving)|benchmarks? show|reduces tokens by|SQLx (is|was) chosen|Rusqlite (is|was) chosen' docs --include=*.md --exclude-dir=superpowers
# V5 — broken relative links (expect no output)
find docs -name '*.md' -not -path 'docs/superpowers/*' | while read f; do d=$(dirname "$f"); grep -oE '\]\([^)#: ]+\.md' "$f" | sed -E 's/^\]\(//' | while read l; do [ -e "$d/$l" ] || echo "BROKEN: $f -> $l"; done; done
```

Until Task 10, V5 may report links to files that later tasks create. Each task checks V5 only for links to files that already exist.

## Review Focus

These failure modes are the most likely to mislead a reader. Each one has an explicit check in its owning task.

1. **Invented agent internals stated as fact** (specific Claude Code / Codex CLI / OpenCode hook names, payloads). Expected: mechanism described abstractly, specifics listed as "to verify". Check: Task 8 Step 2.
2. **`Advanced` policy described as deleting or rewriting agent history, or calling an LLM.** Expected: Advanced is "more aggressive context optimization under user-defined policies" and still bounded by non-goals and preservation invariants. Check: Task 3 Step 2.
3. **Estimated and provider-reported tokens conflated** in analytics or benchmark metrics. Check: Task 5 Step 2 and Task 9 Step 2.
4. **Sensitive output appearing in analytics/log examples, or an API bound to non-loopback by default.** Check: Task 6 Step 2 and Task 7 Step 2.
5. **Fabricated numbers** (savings, latency targets, thresholds). Check: V3 in every task.

---

## File Map

| # | Path | Audience | Phase(s) |
|---|---|---|---|
| 1 | `docs/README.md` | Everyone (entry point) | all |
| 2 | `docs/roadmap.md` | Maintainers, contributors, planners | 1–5 |
| 3 | `docs/architecture/README.md` | Architects, core contributors | all |
| 4 | `docs/architecture/overview.md` | Everyone technical | all |
| 5 | `docs/architecture/open-questions.md` | Maintainers, reviewers | all |
| 6 | `docs/architecture/workspace-and-crates.md` | Rust contributors | 1 |
| 7 | `docs/architecture/configuration.md` | Contributors, end users | 1, 2 |
| 8 | `docs/architecture/security-and-privacy.md` | Security reviewers, contributors, users | 1, 3, 5 |
| 9–17 | `docs/architecture/subsystems/{core,context-engine,output-engine,token-estimator,deduplication-engine,rule-engine,policy-engine,session-manager,analytics-engine}.md` | Core contributors | see Task 3–5 |
| 18 | `docs/integrations/README.md` | Adapter authors, agent users | 3 |
| 19 | `docs/integrations/adapter-interface.md` | Adapter authors | 3 |
| 20 | `docs/integrations/communication-protocol.md` | Adapter & runtime contributors | 3, 5 |
| 21 | `docs/integrations/opencode.md` | OpenCode users, adapter authors | 3 |
| 22 | `docs/integrations/claude-code.md` | Claude Code users, adapter authors | 3 |
| 23 | `docs/integrations/codex-cli.md` | Codex CLI users, adapter authors | 3 |
| 24 | `docs/integrations/custom-adapters.md` | Third-party adapter authors | 3 |
| 25 | `docs/benchmarks/README.md` | Benchmark contributors, reviewers | 2, 5 |
| 26 | `docs/benchmarks/methodology.md` | Benchmark contributors | 2, 5 |
| 27 | `docs/benchmarks/datasets.md` | Benchmark contributors | 2, 5 |
| 28 | `docs/benchmarks/metrics.md` | Benchmark contributors, reviewers | 2, 3, 5 |

---

### Task 1: Architecture overview and open-questions register

**Files:**
- Create: `docs/architecture/overview.md`
- Create: `docs/architecture/open-questions.md`

**Interfaces:**
- Produces: the canonical pipeline stage names that all later docs use. In order: `Adapter Ingress → Session Resolve → Policy Resolve → Token Estimate (original) → Dedup → Rule/Output Filtering → Context Prioritization → Token Estimate (optimized) → Analytics Record → Adapter Egress`. Also open-question IDs `OQ-01…` that later docs cite as `[OQ-NN](../open-questions.md#oq-nn)`.

- [ ] **Step 1: Write `overview.md` with these sections:**
  1. *Purpose & Scope*: from README Overview. Standalone Background Service, not a replacement for agents.
  2. *Problem Statement*: the six problems from README "The Problem", one line each.
  3. *Design Principles*: the 8-principle table verbatim plus the 6 Design Philosophy items.
  4. *Non-Goals*: the six "What TokenMeNoi Is Not" bullets verbatim, plus one sentence on how each constrains the design.
  5. *System Context Diagram*: the README ASCII diagram reproduced exactly, followed by a Mermaid `flowchart TD` with the same four layers (AI Coding Agents → Interface [Agent Adapters, Local API, Hooks/IPC] → Core [8 engines] → Storage & Runtime [SQLite, Filesystem, Local IPC]).
  6. *Data Flow (Proposed)*: a Mermaid `sequenceDiagram` of one tool-output optimization through the canonical stages above. The agent always receives either optimized content or the original (fail-open).
  7. *Subsystem Map*: a table of the 9 subsystems with a one-line responsibility (README wording) and a link to `subsystems/<name>.md`.
  8. *Cross-Cutting Concerns*: links to configuration, security, workspace docs.
  9. Open Questions, Traceability.

- [ ] **Step 2: Write `open-questions.md`**: a table `| ID | Question | README basis | Affects | Target phase |` with at least these rows. Each row has an `<a id="oq-NN">` anchor.
  - OQ-01 Final transport & protocol ("will be determined during implementation"). Phase 3.
  - OQ-02 Rusqlite vs SQLx. Phase 1.
  - OQ-03 Crate home for the Analytics Engine (absent from the proposed tree). Phase 1.
  - OQ-04 Core "pipeline execution" vs `tokenmenoi-engine/src/optimizer/` ownership split. Phase 1.
  - OQ-05 Model-specific tokenizer availability and fallback strategy. Phase 2.
  - OQ-06 Semantic deduplication scope ("may be explored in later development stages"). Phase 4+.
  - OQ-07 OpenCode integration surface (plugin vs other interface). To verify against official docs. Phase 3.
  - OQ-08 Claude Code hook/mechanism inventory. To verify. Phase 3.
  - OQ-09 Codex CLI hook/mechanism inventory. To verify. Phase 3.
  - OQ-10 Local API authentication scheme ("secure handling of local API authentication"). Phase 3.
  - OQ-11 Default data-retention values ("configurable data retention"). Phase 1.
  - OQ-12 Context relevance analysis approach without mandatory LLM. Phase 4.
  - OQ-13 License ("not yet been finalized"). Phase 5.

- [ ] **Step 3: Verify.** Run V1–V4 on the two files. Expected: no output. Check by eye that the ASCII diagram matches README lines 103–137 character for character.

---

### Task 2: Workspace/crate boundaries and configuration schema

**Files:**
- Create: `docs/architecture/workspace-and-crates.md`
- Create: `docs/architecture/configuration.md`

**Interfaces:**
- Consumes: OQ-02, OQ-03, OQ-04 from Task 1.
- Produces: the config section names that subsystem docs reference: `[service]`, `[transport]`, `[policy]`, `[policy.exclusions]`, `[rules]`, `[dedup]`, `[estimator]`, `[session]`, `[storage]`, `[analytics]`, `[security]`, `[logging]`, `[adapters.<name>]` (all **Proposed**).

- [ ] **Step 1: Write `workspace-and-crates.md`:**
  1. *Workspace Layout*: the README tree reproduced, with the README's note that it is proposed.
  2. *Crate Responsibilities*: one subsection per crate. Each lists its modules exactly as in the README, its responsibility, the subsystems it hosts, and the README tech it uses:
     - `tokenmenoi-core` (`context/ policy/ rules/ session/`) → Core, Context Engine, Policy Engine, Rule Engine, Session Manager.
     - `tokenmenoi-engine` (`optimizer/ dedup/ estimator/ output/`) → Deduplication, Token Estimator, Output Engine, optimizer pipeline.
     - `tokenmenoi-adapters` (`opencode/ claude_code/ codex/`) → agent adapters.
     - `tokenmenoi-runtime` (`api/ hooks/ ipc/`) → Axum local API, hook entrypoints, local IPC.
     - `tokenmenoi-storage` (`database/ filesystem/`) → SQLite access (Rusqlite or SQLx), filesystem.
     - `tokenmenoi-cli` (`main.rs`) → Clap CLI.
  3. *Dependency Graph (Proposed)*: a Mermaid graph. cli → runtime → adapters → core; runtime → engine → core; runtime/core → storage. Rule: `tokenmenoi-core` depends on no agent-specific crate (Design Philosophy #3, "Independent Core").
  4. *Subsystem → Crate Matrix*: 9 rows. Analytics marked "Unassigned — see OQ-03".
  5. *Shared Dependencies*: Tokio, Serde, Tracing, which crates use each one (Proposed).
  6. *Testing Layout*: `tests/` (integration), `benches/` (benchmarks), per-crate unit tests (Rust test framework). Each subsystem is independently testable (Design Philosophy #6).
  7. Open Questions (OQ-02/03/04), Traceability.

- [ ] **Step 2: Write `configuration.md`:**
  1. *Principles*: TOML at `config/default.toml`. User overrides. Local-first and safe defaults.
  2. *Resolution Order (Proposed)*: built-in defaults → `config/default.toml` → user config → CLI flags (Clap).
  3. *Schema (Proposed)*: one table per section from the Interfaces list: `| Key | Type | Default | Purpose | Subsystem |`. Required defaults: `policy.level = "safe"`. Transport binds local-only (loopback / IPC) and `security.allow_network = false`. `analytics.exclude_sensitive = true`, `logging.redact_sensitive = true`. Numeric limits use the literal default `"TBD (Phase 1)"` instead of an invented number.
  4. *Annotated Example*: a full `default.toml` code block consistent with the tables.
  5. *Validation*: unknown keys, invalid policy level, and non-loopback bind without `allow_network` are rejected with a clear error. Input validation follows README Security.
  6. Open Questions (OQ-11), Traceability.

- [ ] **Step 3: Verify.** Run V1–V4. Run `grep -nE '"(rusqlite|sqlx)"' docs/architecture/*.md`. Expected: no output (the database backend is not chosen). Check that the example TOML contains no numeric values for limits.

---

### Task 3: Subsystem specs — Core, Policy Engine, Rule Engine

**Files:**
- Create: `docs/architecture/subsystems/core.md` (Phase 1)
- Create: `docs/architecture/subsystems/policy-engine.md` (Phase 2)
- Create: `docs/architecture/subsystems/rule-engine.md` (Phase 2)

**Interfaces:**
- Consumes: pipeline stage names (Task 1), config sections (Task 2).
- Produces (all **Proposed**, illustrative Rust): `enum PolicyLevel { Safe, Balanced, Advanced }`; `struct ContentItem { id, session_id, kind: ContentKind, body: String, metadata }`; `enum ContentKind { TerminalOutput, BuildLog, TestResult, SearchResult, FileContent, Context }`; `struct OptimizationResult { original, optimized, applied: Vec<AppliedOperation>, preserved: Vec<PreservedSpan> }`; `trait Rule { fn id(&self) -> &str; fn applies(&self, item: &ContentItem, level: PolicyLevel) -> bool; fn apply(&self, item: &ContentItem) -> RuleOutcome; }`. Tasks 4–9 reuse these names exactly.

**Subsystem doc extended body** (used here and in Tasks 4–5). Sections, in order:
`Purpose` · `Responsibilities` (README bullets verbatim) · `Position in Pipeline` · `Inputs & Outputs (Proposed)` · `Behavior by Policy Level` (Safe / Balanced / Advanced table) · `Preservation Invariants` · `Proposed Interface` (illustrative Rust) · `Crate & Module Location` · `Configuration` (links to configuration.md sections) · `Metrics Emitted` (feeds Analytics) · `Failure Modes & Fail-Open Behavior` · `Testing Strategy` · `Roadmap Phase` · `Open Questions` · `Traceability`.

- [ ] **Step 1: Write the three docs** using the extended body. Content to pin:
  - **core.md**: README Core bullets. Pipeline orchestration over the canonical stages. Internal event management (Proposed event list: `ItemReceived`, `ItemOptimized`, `ItemPassedThrough`, `SessionStarted`, `SessionEnded`). Background service lifecycle (start / ready / reload config / graceful shutdown) and Tracing-based logging and error handling as Phase 1 items. Fail-open: on any internal error the original content is returned unchanged.
  - **policy-engine.md**: the README level table verbatim. User-defined exclusions and protected information (path globs, command patterns, content kinds, marked-protected spans). Precedence: exclusions/protections override every level. Default level `Safe`. A per-level table showing which rule categories are enabled.
  - **rule-engine.md**: deterministic rules only. The README's four bullets become named rule categories: `collapse-repeated-lines`, `collapse-duplicate-diagnostics`, `limit-output-length`, `preserve-errors-and-paths`, `preserve-test-failures`. Preservation rules run as protections that filtering rules cannot override. The same input and config always give the same output (determinism).

- [ ] **Step 2: Review Focus #2 check.** Run `grep -niE 'delet|rewrite|LLM|history' docs/architecture/subsystems/policy-engine.md`. Each hit must be one of: a statement that Advanced does *not* delete agent history, a statement that it does *not* require an LLM, or the README non-goal quote. Fix any other hit.

- [ ] **Step 3: Verify.** Run V1–V4. V5 for links among existing files.

---

### Task 4: Subsystem specs — Output Engine, Deduplication Engine, Token Estimator

**Files:**
- Create: `docs/architecture/subsystems/output-engine.md` (Phase 2)
- Create: `docs/architecture/subsystems/deduplication-engine.md` (Phase 2)
- Create: `docs/architecture/subsystems/token-estimator.md` (Phase 2)

**Interfaces:**
- Consumes: `ContentItem`, `ContentKind`, `PolicyLevel`, `Rule`, `OptimizationResult` (Task 3).
- Produces (**Proposed**): `trait TokenEstimator { fn estimate(&self, text: &str) -> TokenEstimate; fn strategy(&self) -> EstimationStrategy; }`; `struct TokenEstimate { count: u64, strategy: EstimationStrategy, is_estimate: bool /* always true */ }`; `enum EstimationStrategy { ModelTokenizer(String), Heuristic }`; `enum DedupMatch { Exact, Normalized, HashMatch }`; `struct ContentFingerprint`.

- [ ] **Step 1: Write the three docs** using the extended body:
  - **output-engine.md**: the four README content classes (terminal & repeated command output, build logs & diagnostics, test results, search results). One subsection per class: what is redundant, what must be kept, which Rule categories apply.
  - **deduplication-engine.md**: the three README methods plus repeated-log detection. Normalization steps (Proposed: whitespace, timestamps, ANSI codes, absolute→relative paths only when configured). Hash-based identification. Dedup scope (within item / within session). A repeat is replaced by a back-reference marker so the agent knows content was elided (no silent loss). Semantic dedup explicitly out of scope (OQ-06).
  - **token-estimator.md**: an *Estimated vs Provider-Reported Tokens* section first, as a two-column comparison table. Estimates are labelled in every output. Model-specific strategies with heuristic fallback (OQ-05). Original-vs-optimized comparison. Per-session tracking.

- [ ] **Step 2: Verify.** Run V1–V4. `grep -c 'provider-reported' docs/architecture/subsystems/token-estimator.md` must be ≥ 2.

---

### Task 5: Subsystem specs — Context Engine, Session Manager, Analytics Engine

**Files:**
- Create: `docs/architecture/subsystems/context-engine.md` (Phase 4)
- Create: `docs/architecture/subsystems/session-manager.md` (Phase 1 storage/state, Phase 4 handoff)
- Create: `docs/architecture/subsystems/analytics-engine.md` (Phase 5)

**Interfaces:**
- Consumes: Task 3 & 4 types.
- Produces (**Proposed**): `struct SessionId`; `struct SessionRecord { id, agent, started_at, metadata, optimization_history }`; `struct HandoffPackage`; `struct OptimizationEvent { session_id, item_kind, original_bytes, optimized_bytes, est_tokens_before, est_tokens_after, latency, operations }`.

- [ ] **Step 1: Write the three docs** using the extended body:
  - **context-engine.md**: "prioritizes correctness over aggressive reduction" as its governing rule. Inspection and prioritization. Relevance-based filtering (deterministic in Phase 4; anything beyond → OQ-12). Context dedup delegates to the Deduplication Engine. Handoff preparation. Preservation of important technical information.
  - **session-manager.md**: a section that opens by quoting the README: "without assuming ownership or direct modification of an agent's complete internal conversation history". A *What the Session Manager stores / never stores* table. Session ID & metadata. Optimization history. Recovery. Handoff *metadata* (not transcript rewriting). Persistence via `tokenmenoi-storage`. Retention via `[session]`/`[storage]` config.
  - **analytics-engine.md**: README metrics (original vs optimized size, estimated tokens before/after, reduction ratio defined as a formula, latency, operation counts). Every token field is named `est_*`. Sensitive-output exclusion by default. Report formats via CLI (Proposed `tokenmenoi report`). Crate location "see OQ-03".

- [ ] **Step 2: Review Focus #3 check.** `grep -nE 'tokens?_(before|after)|token(s)? saved' docs/architecture/subsystems/analytics-engine.md`. Every hit must use an `est_` prefix or the word "estimated" on the same line.

- [ ] **Step 3: Verify.** Run V1–V4.

---

### Task 6: Security & Privacy architecture

**Files:**
- Create: `docs/architecture/security-and-privacy.md`

**Interfaces:**
- Consumes: config keys `[security]`, `[logging]`, `[analytics]`, `[storage]` (Task 2). OQ-10, OQ-11.

- [ ] **Step 1: Write the doc:**
  1. *Security Posture*: the six README Security bullets, each a subsection containing Requirement (verbatim) → Design (Proposed) → Config keys → Phase.
  2. *Threat Model (Proposed)*: assets (command output, file content, session metadata, API credential), actors (local user, other local processes, network attacker when network is enabled), trust boundaries (agent ↔ adapter, adapter ↔ runtime, runtime ↔ storage) in a Mermaid diagram.
  3. *Local API Authentication*: requirement and design options. Final scheme → OQ-10.
  4. *Sensitive Output Handling*: detection classes (Proposed: env-var-like secrets, tokens, keys, user-configured patterns). Excluded from analytics and diagnostic logs by default. Never stored in plaintext analytics.
  5. *Resource Limits & Input Validation*: max input size, concurrency, queue depth, all as `TBD (Phase 1)` config keys.
  6. *Data Retention & User Control*: what is stored and where, and how to purge it (Proposed CLI command).
  7. *No External Calls*: no mandatory cloud or LLM calls. Any future optional external feature is off by default.
  8. Open Questions, Traceability.

- [ ] **Step 2: Review Focus #4 check.** `grep -nE '0\.0\.0\.0|bind.*public|allow_network *= *true' docs -r --include=*.md --exclude-dir=superpowers`. Every hit must be in a "do not / only when explicitly configured" context.

- [ ] **Step 3: Verify.** Run V1–V4.

---

### Task 7: Adapter interface and communication protocol

**Files:**
- Create: `docs/integrations/adapter-interface.md`
- Create: `docs/integrations/communication-protocol.md`

**Interfaces:**
- Consumes: `ContentItem`, `OptimizationResult`, `SessionId`, `PolicyLevel`.
- Produces (**Proposed**): `trait AgentAdapter { fn name(&self) -> &str; fn capabilities(&self) -> AdapterCapabilities; async fn on_event(&self, event: AgentEvent) -> AdapterResponse; }`; `struct AdapterCapabilities { tool_output: bool, context_access: bool, session_events: bool, can_modify_output: bool }`; `enum AgentEvent { SessionStart, ToolOutput, ContextSnapshot, SessionEnd }`; lifecycle hooks `register → handshake → session_start → (tool_output | context_snapshot)* → session_end → shutdown`. Message envelope `{ version, adapter, session_id, kind, payload }`. Tasks 8 uses these names.

- [ ] **Step 1: Write `adapter-interface.md`:** why adapters exist (README: "not every agent provides access to the same internal context or lifecycle events"). Capability negotiation instead of assumed universality. The trait. Lifecycle sequence (Mermaid). Fail-open contract (an adapter or service failure must never block the agent). Versioning. Testing an adapter (contract test suite in `tests/`). Integration Reliability metric hooks.

- [ ] **Step 2: Write `communication-protocol.md`:** the four README transports in a comparison table (HTTP via Axum, local IPC, Windows named pipes, Unix domain sockets): platform, use case, auth approach. Default local-only binding. Proposed HTTP endpoints, each marked Proposed: `GET /v1/health`, `POST /v1/sessions`, `POST /v1/optimize`, `POST /v1/sessions/{id}/end`, `GET /v1/sessions/{id}/stats`. The message envelope as Serde-JSON. Error model. Timeouts and fail-open. Platform support (Windows & Linux, Phase 5). The closing statement: "The final protocol and transport strategy will be determined during implementation" (OQ-01).

- [ ] **Step 3: Verify.** Run V1–V4. `grep -n 'determined during implementation' docs/integrations/communication-protocol.md` must return ≥ 1 line.

---

### Task 8: Agent integration designs

**Files:**
- Create: `docs/integrations/opencode.md`
- Create: `docs/integrations/claude-code.md`
- Create: `docs/integrations/codex-cli.md`
- Create: `docs/integrations/custom-adapters.md`

**Interfaces:**
- Consumes: `AgentAdapter`, `AdapterCapabilities`, `AgentEvent`, envelope, endpoints (Task 7).

- [ ] **Step 1: Write each agent doc** with sections: *Integration Direction* (README table row verbatim) · *Module* (`crates/tokenmenoi-adapters/src/<opencode|claude_code|codex>/`) · *Expected Capabilities (to verify)*: the `AdapterCapabilities` table with each value "To verify" · *Integration Flow (Proposed)*: a Mermaid sequence through the abstract lifecycle · *Installation & Configuration (Proposed)*: `[adapters.<name>]` · *Limitations*: what TokenMeNoi will not touch (agent internal history) · *Verification Checklist*: questions to answer from the agent's official docs before implementation · Open Questions (OQ-07/08/09) · Traceability.
  **custom-adapters.md**: a step-by-step guide to implementing `AgentAdapter`, choosing a transport, the capability declaration, and the contract test checklist. The README's "Extensible" principle.

- [ ] **Step 2: Review Focus #1 check.** `grep -nE 'PreToolUse|PostToolUse|UserPromptSubmit|SessionStart hook|notify|plugin\.ts|\.claude/settings' docs/integrations/*.md`. Each hit must sit in a "To verify" / Verification Checklist / Open Questions context, never in a statement of fact.

- [ ] **Step 3: Verify.** Run V1–V4.

---

### Task 9: Benchmarks — methodology, datasets, metrics

**Files:**
- Create: `docs/benchmarks/methodology.md`
- Create: `docs/benchmarks/datasets.md`
- Create: `docs/benchmarks/metrics.md`

**Interfaces:**
- Consumes: `TokenEstimate`, `OptimizationEvent` field names, `PolicyLevel`.

- [ ] **Step 1: Write `methodology.md`:** the six README Benchmarking Principles. Each is a subsection: Principle (verbatim) → How the harness enforces it (Proposed). Harness location `benches/` and `tests/`. Run matrix: dataset × policy level × estimation strategy. Environment capture (OS, CPU, Rust version, commit). Reporting template with an empty results table headed "No results yet". Publication policy: README "will not claim specific token savings until reproducible measurements are available".

- [ ] **Step 2: Write `metrics.md`:** one subsection per README metric (Token Reduction, Processing Latency, Memory Usage, CPU Usage, Output Fidelity, Integration Reliability). Each has Definition, Formula, Measurement method, Unit, Tooling (Proposed), and Pass criterion "TBD — set after baseline (Phase 2)". Ratios are written as fractions `1 − after/before` (no `× 100%`, so V3 stays clean). Token Reduction uses `est_tokens_before` / `est_tokens_after` and a separate optional provider-reported column, never merged. Output Fidelity is defined as the presence of all must-preserve spans (errors, file paths, test failures) annotated in the dataset.

- [ ] **Step 3: Write `datasets.md`:** dataset categories mapped to the Output Engine classes (terminal, build logs, diagnostics, test results, search results, repeated outputs, context snapshots). Annotation format for must-preserve spans (Proposed JSON/TOML sidecar). Sourcing rules: synthetic or permissively licensed, no secrets or personal data, scrubbing procedure. Versioning. "Publish where possible" (Principle 6).

- [ ] **Step 4: Review Focus #3 & #5 check.** Run V3. `grep -niE 'provider' docs/benchmarks/metrics.md` must show provider-reported tokens kept as a separate measure.

- [ ] **Step 5: Verify.** Run V1–V4.

---

### Task 10: Indexes, roadmap, and whole-tree verification

**Files:**
- Create: `docs/README.md`
- Create: `docs/roadmap.md`
- Create: `docs/architecture/README.md`, `docs/integrations/README.md`, `docs/benchmarks/README.md`

- [ ] **Step 1: Write the three section indexes:** for each file in the section, one line giving purpose, audience, and phase.

- [ ] **Step 2: Write `docs/README.md`:** status banner, "How to read these docs" by audience (architect / Rust contributor / adapter author / benchmark contributor / security reviewer → suggested reading order), the full file list with links, documentation conventions (Proposed labelling, Traceability tables, OQ register), and a README-section → doc coverage table covering every README H2/H3 section.

- [ ] **Step 3: Write `docs/roadmap.md`:** the five phases with every README checklist item verbatim (unchecked). Under each item, links to the spec docs that define it. Use the mapping below.
  - Phase 1: workspace-and-crates, configuration, core (lifecycle, logging/errors), session-manager, security (retention).
  - Phase 2: output-engine, deduplication-engine, token-estimator, rule-engine, policy-engine, benchmarks/methodology (baseline).
  - Phase 3: adapter-interface, opencode, claude-code, codex-cli, custom-adapters, communication-protocol, metrics (Integration Reliability).
  - Phase 4: context-engine, session-manager (handoff), OQ-06/OQ-12.
  - Phase 5: analytics-engine, benchmarks (publish), communication-protocol (Windows/Linux), security, OQ-13.
  Also add a reverse table: doc → phase(s).

- [ ] **Step 4: Whole-tree verification.** Run V1–V5. Expected: no output from any of them. Run `find docs -name '*.md' -not -path 'docs/superpowers/*' | wc -l`. Expected: `28`.

- [ ] **Step 5: README coverage check.** For each README section in the Table of Contents, confirm a row exists in the `docs/README.md` coverage table: `grep -c 'README.md#' docs/README.md` ≥ 16.

- [ ] **Step 6: Hand off.** Report the file list and any OQ items added during writing. Ask the user whether to commit (branch `docs/initial-design-docs`).
