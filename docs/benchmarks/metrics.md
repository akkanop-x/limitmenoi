# Benchmark Metrics

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Benchmark contributors, reviewers  ·  **Roadmap phase(s):** Phase 2 (baseline), Phase 3 (integration reliability), Phase 5 (publication)  ·  **Up:** [Benchmarks index](README.md)

---

## Overview

The six planned measurements (README "Planned Measurements"):

| Metric | Purpose (README) |
|---|---|
| **Token Reduction** | Measure estimated token savings. |
| **Processing Latency** | Measure optimization overhead. |
| **Memory Usage** | Evaluate background service resource consumption. |
| **CPU Usage** | Evaluate processing efficiency. |
| **Output Fidelity** | Ensure important information is preserved. |
| **Integration Reliability** | Measure adapter stability. |

Pass criteria are **not** set in this document. Each is "TBD — set after baseline (Phase 2)". Ratios are written as fractions, not percentages.

## Token Reduction

- **Definition:** the reduction in *estimated* tokens between original and optimized content for the same input.
- **Formula:** `est_reduction_ratio = 1 − (Σ est_tokens_after / Σ est_tokens_before)`, computed per dataset, policy level, and estimation strategy. Also reported: `byte_reduction_ratio` using bytes.
- **Measurement method:** pipeline benchmark over the dataset ([methodology.md](methodology.md#run-matrix)). The same strategy is used for before and after.
- **Unit:** dimensionless fraction; token counts are estimated tokens.
- **Tooling (Proposed):** `benches/pipeline/`, the [Token Estimator](../architecture/subsystems/token-estimator.md).
- **Provider-reported tokens:** measured only in end-to-end runs through a real agent integration that exposes them. They are reported in a **separate** column (`provider_input_tokens`, `provider_output_tokens`) and never merged with, substituted for, or averaged with `est_*` values.
- **Pass criterion:** TBD — set after baseline (Phase 2). Token Reduction is only valid for a run whose Output Fidelity passes.

## Processing Latency

- **Definition:** time added by TokenMeNoi to deliver one item.
- **Formula:** distribution (p50, p95, p99, max) of per-item latency, (a) inside the pipeline, total and per stage, and (b) end-to-end through each transport.
- **Measurement method:** warm-up iterations discarded; measured separately from token runs (Benchmarking Principle #4).
- **Unit:** time per item.
- **Tooling (Proposed):** Rust benchmark harness in `benches/`; Tracing span timings for per-stage breakdown.
- **Pass criterion:** TBD — set after baseline (Phase 2).

## Memory Usage

- **Definition:** resident memory of the background service.
- **Formula:** idle resident memory; peak resident memory during a dataset run; growth over a long-running session (leak check).
- **Measurement method:** OS-level process measurement sampled during runs, on Windows and Linux.
- **Unit:** bytes.
- **Tooling (Proposed):** OS process statistics collected by the harness.
- **Pass criterion:** TBD — set after baseline (Phase 2).

## CPU Usage

- **Definition:** processor time consumed by the service.
- **Formula:** CPU time per item processed; idle CPU usage of the service with no traffic.
- **Measurement method:** OS-level process CPU time sampled during and between dataset runs.
- **Unit:** CPU time per item; fraction of one core when idle.
- **Tooling (Proposed):** OS process statistics collected by the harness.
- **Pass criterion:** TBD — set after baseline (Phase 2).

## Output Fidelity

- **Definition:** whether every piece of important information in the input is still present in the optimized output.
- **Formula:** `fidelity = preserved_must_keep_spans / total_must_keep_spans`, where must-keep spans are the annotated errors, file paths, test-failure details, and summary lines in the dataset ([datasets.md](datasets.md#annotation-format)). A span is preserved if it appears byte-for-byte in the output. **Repeated identical spans:** when the same span text occurs several times in the input and the occurrences are collapsed by design (`collapse-duplicate-diagnostics`, deduplication), the group counts as preserved if one copy survives byte-for-byte and the output contains the marker recording the repetition (count or back-reference). Distinct spans, including spans that differ only in a volatile field, must each survive.
- **Measurement method:** run on every dataset item at every policy level, as a test, not only as a benchmark.
- **Unit:** fraction.
- **Tooling (Proposed):** `tests/fidelity/`.
- **Pass criterion:** every annotated must-keep span is preserved (README Design Philosophy #2: "Reducing token consumption must never take priority over preserving essential technical information"). Any loss is a failing test.

## Integration Reliability

- **Definition:** how stably each adapter operates with its agent and the runtime.
- **Formula (Proposed):**
  - contract-test pass rate per adapter ([adapter-interface.md](../integrations/adapter-interface.md#testing-an-adapter));
  - fail-open correctness: fraction of injected failures (service down, timeout, malformed response) in which the agent received the original content;
  - error rate and pass-through rate during long-running sessions;
  - recovery after service restart.
- **Measurement method:** automated contract tests per adapter, plus scripted long-running sessions where the agent mechanism allows automation.
- **Unit:** fractions and counts.
- **Tooling (Proposed):** `tests/integration/adapters/`.
- **Pass criterion:** fail-open correctness must hold in every injected failure. Other criteria TBD — set during Phase 3.

## Open Questions

- [OQ-05](../architecture/open-questions.md#oq-05) — tokenizer availability affects Token Reduction strategies.
- [OQ-07](../architecture/open-questions.md#oq-07), [OQ-08](../architecture/open-questions.md#oq-08), [OQ-09](../architecture/open-questions.md#oq-09) — whether provider-reported usage and automation are available per agent.

## Traceability

| Section in this doc | README section |
|---|---|
| Overview | [Planned Measurements](../../README.md#planned-measurements) |
| Token Reduction | [Planned Measurements](../../README.md#planned-measurements), [Benchmarking Principles](../../README.md#benchmarking-principles) #1–#3, [9. Analytics Engine](../../README.md#9-analytics-engine) |
| Processing Latency | [Benchmarking Principles](../../README.md#benchmarking-principles) #4 |
| Memory Usage, CPU Usage | [Planned Measurements](../../README.md#planned-measurements), [Project Goals](../../README.md#project-goals) (Lightweight) |
| Output Fidelity | [Benchmarking Principles](../../README.md#benchmarking-principles) #5, [Design Philosophy](../../README.md#design-philosophy) #2 |
| Integration Reliability | [Planned Measurements](../../README.md#planned-measurements), [Development Roadmap](../../README.md#development-roadmap) Phase 3 |
