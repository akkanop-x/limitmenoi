# Local Communication Protocol

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Adapter authors, runtime contributors  ·  **Roadmap phase(s):** Phase 3 — Agent Integration (protocols), Phase 5 — Analytics and Release (Windows and Linux support)  ·  **Up:** [Integrations index](README.md)

---

## Transports

README "Communication": the service is expected to support local communication mechanisms such as HTTP API, local IPC, operating-system-specific named pipes, and Unix domain sockets.

| Transport | Platform | Typical use | Access control (Proposed) |
|---|---|---|---|
| **HTTP API** (Axum) | All | Adapters written in any language; CLI reports; tooling | Loopback bind only by default; API credential ([OQ-10](../architecture/open-questions.md#oq-10)) |
| **Local IPC** (generic) | All | Low-overhead adapter ↔ runtime messaging | Implemented by one of the two transports below |
| **Named pipes** | Windows | IPC on Windows | Pipe ACL restricted to the owning user |
| **Unix domain sockets** | Linux, macOS | IPC on Unix-like systems | Socket file with owner-only permissions; peer credential check |

The same message envelope is carried over every transport.

**The final protocol and transport strategy will be determined during implementation** (README; [OQ-01](../architecture/open-questions.md#oq-01)).

## Defaults

- Default transport: IPC (Proposed).
- HTTP, when enabled, binds to `127.0.0.1`. Non-loopback binding requires `security.allow_network = true` ([Security](../architecture/security-and-privacy.md)).
- No transport is reachable from the network by default.

## Message Envelope (Proposed)

Serialized with Serde as JSON:

```json
{
  "version": "1",
  "adapter": "claude_code",
  "session_id": "claude_code:abc123",
  "kind": "tool_output",
  "payload": {
    "content_kind": "TestResult",
    "body": "…",
    "metadata": { "command": "cargo test", "exit_code": 101, "cwd": "/path/to/project" }
  }
}
```

| Field | Meaning |
|---|---|
| `version` | Protocol version ([adapter-interface.md — Versioning](adapter-interface.md#versioning)) |
| `adapter` | Adapter name (`opencode`, `claude_code`, `codex`, or a custom name) |
| `session_id` | Namespaced session identifier |
| `kind` | `register`, `session_start`, `tool_output`, `context_snapshot`, `session_end`, `shutdown` |
| `payload` | Kind-specific body |

Response:

```json
{
  "version": "1",
  "status": "optimized",
  "body": "…optimized content with elision markers…",
  "applied": [{ "rule": "collapse-repeated-lines", "lines_removed": "…" }],
  "estimate": { "est_tokens_before": "…", "est_tokens_after": "…", "strategy": "Heuristic", "is_estimate": true }
}
```

`status` is one of `optimized`, `passed_through` (with `reason`), or `error` (with `code`). Values shown as `"…"` are placeholders, not sample figures.

## HTTP Endpoints (Proposed)

| Method & path | Purpose | Status |
|---|---|---|
| `GET /v1/health` | Liveness and protocol version | Proposed |
| `POST /v1/sessions` | Start or resume a session (`session_start`) | Proposed |
| `POST /v1/optimize` | Optimize one item (`tool_output` / `context_snapshot`) | Proposed |
| `POST /v1/sessions/{id}/end` | End a session | Proposed |
| `GET /v1/sessions/{id}/stats` | Session analytics (numbers only, estimates labelled) | Proposed |

All endpoints require authentication except possibly `/v1/health` (decided with [OQ-10](../architecture/open-questions.md#oq-10)).

## Error Model (Proposed)

| Code | Meaning | Adapter action |
|---|---|---|
| `unauthorized` | Missing or invalid credential | Pass through; surface a configuration hint once |
| `invalid_request` | Schema validation failed | Pass through; log |
| `too_large` | Input exceeds `security.max_input_bytes` | Pass through |
| `busy` | Concurrency limit reached | Pass through |
| `unsupported_version` | Protocol mismatch | Pass-through mode for the session |
| `internal` | Unexpected error | Pass through |

Every error leads to the same outcome for the agent: the original content, unchanged.

## Timeouts & Fail-Open

- The adapter sets a client-side timeout per request. The runtime enforces `service.optimization_timeout`. Both values are set after latency benchmarks ([OQ-14](../architecture/open-questions.md#oq-14)).
- On timeout, the adapter delivers the original content. A late response is discarded.
- Connection refused (service not running) is handled immediately as pass-through.

## Platform Support

| Platform | IPC transport | Notes |
|---|---|---|
| Windows | Named pipes | Phase 5: "Improve Windows and Linux support" |
| Linux | Unix domain sockets | Phase 5 |
| macOS | Unix domain sockets | Not named in the README roadmap; expected to work through the same Unix code path, not a release commitment |

## Open Questions

- [OQ-01](../architecture/open-questions.md#oq-01) — final protocol and transport strategy.
- [OQ-10](../architecture/open-questions.md#oq-10) — authentication.
- [OQ-14](../architecture/open-questions.md#oq-14) — timeouts and limits.

## Traceability

| Section in this doc | README section |
|---|---|
| Transports | [Communication](../../README.md#communication), [Technology Stack](../../README.md#technology-stack) (Axum, HTTP / Local IPC) |
| Defaults | [Security and Privacy](../../README.md#security-and-privacy) |
| Message Envelope, HTTP Endpoints | [Technology Stack](../../README.md#technology-stack) (Serde, Axum) — Proposed design |
| Error Model, Timeouts & Fail-Open | [What TokenMeNoi Is Not](../../README.md#what-tokenmenoi-is-not) (not a mandatory API gateway) |
| Platform Support | [Development Roadmap](../../README.md#development-roadmap) Phase 5 |
