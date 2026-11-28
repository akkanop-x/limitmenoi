# Benchmarking Methodology

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Benchmark contributors, reviewers  ·  **Roadmap phase(s):** Phase 2 — "Establish baseline performance benchmarks"; Phase 5 — "Publish reproducible benchmarks"  ·  **Up:** [Benchmarks index](README.md)

---

## Publication Policy

README: **"LimitMeNoi will not claim specific token savings until reproducible measurements are available."**

- No document, README badge, release note, or commit message states a savings figure, latency figure, or resource figure unless it was produced by the method in this document and published with its dataset version and environment.
- There are **no results yet**.

## Benchmarking Principles

The six README principles, each with how the harness enforces it.

### 1. Compare original and optimized content using the same test inputs.

**Enforcement (Proposed):** each run takes a fixed, versioned dataset ([datasets.md](datasets.md)). For each item the harness records the original and the optimized output from the same input. Results are only compared across runs that use the same dataset version.

### 2. Use model-compatible tokenizers where available.

**Enforcement (Proposed):** the run matrix includes every available `ModelTokenizer` strategy. Heuristic results are reported separately and labelled `Heuristic` ([Token Estimator](../architecture/subsystems/token-estimator.md), [OQ-05](../architecture/open-questions.md#oq-05)).

### 3. Separate estimated token savings from actual provider usage.

**Enforcement (Proposed):** reports have separate sections for estimated tokens (`est_*`) and for provider-reported usage (only when it was actually obtained from an agent integration in an end-to-end run). The two are never combined into one figure.

### 4. Measure optimization latency independently.

**Enforcement (Proposed):** latency is measured inside the pipeline (per stage and total) and end-to-end through the transport, in separate runs from token measurement, with warm-up iterations discarded.

### 5. Verify that important errors and technical details remain intact.

**Enforcement (Proposed):** every dataset item carries annotated must-preserve spans. The **Output Fidelity** metric ([metrics.md](metrics.md#output-fidelity)) must be checked in every run. A configuration that loses any must-preserve span fails the run, whatever its token reduction.

### 6. Publish benchmark methodology and test datasets where possible.

**Enforcement (Proposed):** this document, the harness code (`benches/`), the dataset manifests, and raw result files are published together. Datasets that cannot be published (for licensing or privacy) are described, and runs on them are labelled "unpublished dataset".

## Harness

| Part | Location (Proposed) |
|---|---|
| Micro-benchmarks (per engine/rule) | `benches/` (Rust benchmark harness) |
| Pipeline benchmarks (dataset-driven) | `benches/pipeline/` |
| Fidelity checks | `tests/fidelity/` (run as tests, so failures block merges) |
| Integration reliability runs | `tests/integration/adapters/` |
| Dataset manifests | `benches/datasets/` |

## Run Matrix

Each published run covers:

| Dimension | Values |
|---|---|
| Dataset | each dataset category ([datasets.md](datasets.md#categories)) at a fixed version |
| Policy level | `Safe`, `Balanced`, `Advanced` |
| Estimation strategy | each available model tokenizer + `Heuristic` |
| Transport (latency runs) | in-process, IPC, HTTP |
| Platform | Windows, Linux |

## Environment Capture

Every result file records: OS and version, CPU model and core count, memory, Rust toolchain version, LimitMeNoi commit hash, configuration file used, dataset version, and the date. Results without this record are not published.

## Reporting Template

```markdown
## Benchmark run — <date>, commit <hash>, dataset <name>@<version>

Environment: <OS>, <CPU>, <memory>, rustc <version>

| Dataset | Level | Strategy | Items | est_tokens_before | est_tokens_after | est_reduction_ratio | Fidelity | p50 latency | p95 latency |
|---|---|---|---|---|---|---|---|---|---|
| No results yet | | | | | | | | | |

Provider-reported usage (separate; end-to-end runs only):
| Agent | Run | provider_input_tokens | provider_output_tokens |
|---|---|---|---|
| No results yet | | | |

Notes: token figures are estimates unless in the provider-reported table.
```

## Baseline (Phase 2)

The first baseline run establishes the reference that later changes are compared against, and the measurements from which default thresholds ([OQ-14](../architecture/open-questions.md#oq-14)) are chosen. It is recorded internally and published only when the Phase 5 publication criteria are met.

## Open Questions

- [OQ-05](../architecture/open-questions.md#oq-05) — available tokenizers.
- [OQ-14](../architecture/open-questions.md#oq-14) — thresholds derived from baseline.

## Traceability

| Section in this doc | README section |
|---|---|
| Publication Policy | [Performance and Benchmarking](../../README.md#performance-and-benchmarking), [Project Status](../../README.md#project-status) |
| Benchmarking Principles 1–6 | [Benchmarking Principles](../../README.md#benchmarking-principles) |
| Harness | [Repository Structure](../../README.md#repository-structure) (`benches/`, `tests/`) |
| Run Matrix | [7. Policy Engine](../../README.md#7-policy-engine), [Development Roadmap](../../README.md#development-roadmap) Phase 5 (Windows and Linux) |
| Baseline | [Development Roadmap](../../README.md#development-roadmap) Phase 2 |
