# Security & Privacy Architecture

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Security reviewers, contributors, users  ·  **Roadmap phase(s):** Phase 1 (storage, logging, limits), Phase 3 (local API authentication), Phase 5 (hardening for release)  ·  **Up:** [Architecture index](README.md)

---

## Security Posture

README: "LimitMeNoi is intended to operate locally by default." LimitMeNoi handles terminal output, file content, and test logs, which can contain secrets. The design therefore treats every input as potentially sensitive and every default as the safest option.

### 1. No mandatory cloud processing or external LLM API calls

- **Requirement (README):** "No mandatory cloud processing or external LLM API calls."
- **Design (Proposed):** No subsystem has a network client in its basic optimization path. The `limitmenoi-core` and `limitmenoi-engine` crates do not depend on HTTP client libraries. Any future optional external feature must be off by default and enabled explicitly.
- **Config:** none (structural).
- **Phase:** all.

### 2. Local-only service communication by default

- **Requirement (README):** "Local-only service communication by default (no network-accessible API without explicit user configuration)."
- **Design (Proposed):** IPC (named pipes / Unix domain sockets) is the default transport. HTTP binds to loopback (`127.0.0.1`) only. Binding to any non-loopback address is refused unless `security.allow_network = true` is set explicitly, and the service logs a warning at startup when it is.
- **Config:** `[transport]`, `security.allow_network`.
- **Phase:** 3.

### 3. Explicit control over stored session information and configurable data retention

- **Requirement (README):** "Explicit control over stored session information and configurable data retention."
- **Design (Proposed):** metadata-only storage by default (`storage.persist_content = false`). Retention windows for sessions and analytics, enforced by a periodic purge task. A user command purges everything or a subset (see [Data Retention & User Control](#data-retention--user-control)).
- **Config:** `[session].retention`, `[analytics].retention`, `[storage]`.
- **Phase:** 1.

### 4. Protection of sensitive command output

- **Requirement (README):** "Protection of sensitive command output (excluded from analytics and diagnostic logs by default)."
- **Design (Proposed):** see [Sensitive Output Handling](#sensitive-output-handling).
- **Config:** `analytics.exclude_sensitive`, `logging.redact_sensitive`, `security.sensitive_patterns`.
- **Phase:** 1 (logging), 5 (analytics).

### 5. Secure handling of local API authentication

- **Requirement (README):** "Secure handling of local API authentication."
- **Design (Proposed):** see [Local API Authentication](#local-api-authentication).
- **Config:** `security.auth`.
- **Phase:** 3.

### 6. Input validation and resource limits

- **Requirement (README):** "Input validation and resource limits."
- **Design (Proposed):** see [Resource Limits & Input Validation](#resource-limits--input-validation).
- **Config:** `security.max_input_bytes`, `security.max_concurrent_requests`, `service.optimization_timeout`.
- **Phase:** 1.

## Threat Model (Proposed)

**Assets**

- Command output and file content passing through the pipeline (may contain secrets, tokens, personal data).
- Session metadata and analytics (reveal what the developer works on).
- The local API credential.
- Integrity of the content returned to the agent (a tampered response could mislead the agent).

**Actors**

- The local user (trusted).
- Other local processes and other local users on a shared machine (untrusted).
- A network attacker — relevant **only** if the user enables network access.
- Malicious content inside tool output (for example text crafted to look like instructions). LimitMeNoi treats content as data and never executes or interprets it.

**Trust boundaries**

```mermaid
flowchart LR
    subgraph Agent["Agent process (trusted by user)"]
        A[AI coding agent]
    end
    subgraph TMN["LimitMeNoi service"]
        AD[Adapter / hook entry]
        RT[Runtime: API / IPC]
        CO[Core + Engine]
        ST[(Storage)]
    end
    O[Other local processes] -. "B2: must authenticate" .-> RT
    A -- "B1: adapter ↔ runtime" --> AD --> RT --> CO
    CO -- "B3: runtime ↔ storage" --> ST
    N[Network] -. "blocked unless allow_network = true" .-> RT
```

| Boundary | Control |
|---|---|
| B1 adapter ↔ runtime | Authenticated local transport; message schema validation; size limits |
| B2 other local processes ↔ runtime | OS permissions on sockets/pipes (owner-only); API credential |
| B3 runtime ↔ storage | Data directory with owner-only permissions; metadata-only default; retention |

## Local API Authentication

- **Requirement:** "Secure handling of local API authentication."
- **Design options (Proposed):**
  1. A per-install random token stored in a file readable only by the owning user, sent with each HTTP request.
  2. OS-level peer credentials and owner-only permissions on Unix domain sockets and Windows named pipes.
  3. Both: OS permissions for IPC, token for HTTP.
- **Rules regardless of option:** the credential is never logged, never included in analytics, never placed in URLs, and is compared in constant time.
- **Decision:** [OQ-10](open-questions.md#oq-10).

## Sensitive Output Handling

*All content in this section is **Proposed**.*

**Detection classes (Proposed):**

- Environment-variable assignments whose names suggest secrets (for example names containing `TOKEN`, `SECRET`, `PASSWORD`, `KEY`).
- Credential-shaped strings: private-key blocks, bearer tokens, connection strings containing passwords.
- Content from paths or commands the user excluded via policy.
- User-configured `security.sensitive_patterns`.

**Implementation (Phase 1):** `limitmenoi-core` module `sensitive` provides the detector. Built-in classes: private-key blocks (also when truncated, with no END line); well-known credential prefixes (AWS `AKIA`, GitHub `ghp_`/`github_pat_`, Slack `xox?-`); `Authorization` headers and bearer tokens; passwords inside `scheme://user:password@host` URLs; and values assigned to names that contain `password`, `passwd`, `passphrase`, `secret`, `token`, `credential` or a `key` suffix (`API_KEY`, `access_token`, `db_password`), written as `name=value`, `"name": value` (JSON), `name: value` at the start of a line (YAML, headers) or `--name value` (flags). Names are kept and only values are replaced with `[REDACTED]`; a user pattern's whole match is replaced, and a user pattern that matches the empty string is rejected. Lookalikes such as `MONKEY=`, `PWD=` and `unexpected token: foo` are not redacted, and neither are quantities: a name ending in `tokens`, `count`, `limit`, `budget` or `usage` whose value is a plain number (`max_tokens=4096`), so token counts stay visible. The same name with a non-numeric value (`refresh_tokens=abc`) is still redacted. Also matched: `name: "quoted value"` anywhere (derived `Debug` output) and `--name "quoted value"`. In diagnostic logs, a field whose **name** marks a secret (`password = ...`, `api_key = ...`) is redacted whole. Diagnostic logs redact each field value **before** it is escaped and written (text or JSON), so escaping cannot hide a secret from the detector and redaction cannot break the output format; text output also escapes line breaks in values so a value cannot forge a log line. Setting `logging.redact_sensitive = false` turns this off for metadata only; content bodies are still never logged.

**Handling:**

| Destination | Default behavior for sensitive items |
|---|---|
| Content returned to the agent | Unchanged by redaction. LimitMeNoi optimizes; it does not censor what the agent already has access to. Sensitive spans are treated as protected. |
| Diagnostic logs | Never logged (content bodies are not logged at all; metadata is redacted) |
| Analytics | Excluded; only a count of excluded items is kept |
| Session storage | Not stored (`persist_content = false`); never stored in plaintext analytics even when content persistence is enabled |

## Resource Limits & Input Validation

*All content in this section is **Proposed**.*

| Control | Behavior | Default |
|---|---|---|
| Maximum input size | Larger items pass through unprocessed (fail-open) | `TBD (Phase 1)` — [OQ-14](open-questions.md#oq-14) |
| Concurrent requests | Excess requests are queued, then pass through when the queue is full | `TBD (Phase 1)` |
| Optimization timeout | Original content returned on timeout | `TBD (Phase 1)` |
| Schema validation | Malformed messages are rejected with an error response; nothing crashes the service | always on |
| Regex safety | User patterns are compiled with a linear-time regex engine and size limits to prevent pathological backtracking | always on |

The thresholds are measured with the [benchmarks](../benchmarks/metrics.md) (Memory Usage, CPU Usage, Processing Latency) before defaults are set.

## Data Retention & User Control

- **What is stored:** see the table in [Session Manager — Ownership Boundary](subsystems/session-manager.md#ownership-boundary).
- **Where:** `storage.data_dir` (a platform-specific user data directory) with owner-only permissions. On Unix, directories LimitMeNoi creates are `0700` and the database file is `0600` (an existing file readable by others is tightened to `0600`); existing directories are not changed. On Windows, the default location under `%LOCALAPPDATA%` is private to the user through its inherited access control list; a custom `storage.data_dir` keeps whatever access control its location has.
- **Retention:** `session.retention` (default `"7d"`), `analytics.retention` (default `"30d"`) ([OQ-11](open-questions.md#oq-11)). Expired records are purged at service start and when a new session starts (a fixed periodic interval waits for [OQ-14](open-questions.md#oq-14)). Deleted records are zeroed when their pages are written back to the database file (`secure_delete`); an explicit purge checkpoints the write-ahead log so this happens immediately (best effort).
- **Purge (implemented):** `limitmenoi data purge --all` or `limitmenoi data purge --session <id>`; `limitmenoi data path` prints the database location. **Proposed:** `--before <date>`.
- **Inspect (Proposed CLI):** `limitmenoi data show` lists what is stored, without content.

## No External Calls

Basic optimization performs no network requests of any kind (Design Philosophy #1). Tests enforce this ([AGENTS.md](../../AGENTS.md) §3.4: "No external calls"). Any future optional capability that needs the network must be off by default, documented here, and must be enabled explicitly by the user.

## Open Questions

- [OQ-10](open-questions.md#oq-10) — authentication scheme.
- [OQ-14](open-questions.md#oq-14) — numeric limits.
- A `SECURITY.md` vulnerability-reporting policy (listed in the README repository tree) is to be written before the first public release.

## Traceability

| Section in this doc | README section |
|---|---|
| Security Posture §1–§6 | [Security and Privacy](../../README.md#security-and-privacy) (each bullet) |
| Threat Model | [Security and Privacy](../../README.md#security-and-privacy), [Communication](../../README.md#communication) |
| Local API Authentication | [Security and Privacy](../../README.md#security-and-privacy) |
| Sensitive Output Handling | [Security and Privacy](../../README.md#security-and-privacy) |
| Resource Limits & Input Validation | [Security and Privacy](../../README.md#security-and-privacy), [Performance and Benchmarking](../../README.md#performance-and-benchmarking) |
| Data Retention & User Control | [Security and Privacy](../../README.md#security-and-privacy), [8. Session Manager](../../README.md#8-session-manager) |
| No External Calls | [Design Philosophy](../../README.md#design-philosophy) #1, [Project Goals](../../README.md#project-goals) |
