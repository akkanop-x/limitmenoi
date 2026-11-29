# Configuration (`config/default.toml`)

> **Status: Design specification — Planning / Pre-development.** Nothing described here is implemented. Source of truth: [README.md](../../README.md).

**Audience:** Contributors, end users configuring LimitMeNoi  ·  **Roadmap phase(s):** Phase 1 — Foundation (configuration management), Phase 2 — Optimization Engine (rules & policies)  ·  **Up:** [Architecture index](README.md)

---

## Principles

- Configuration uses **TOML** (README "Technology Stack"). The shipped defaults live at `config/default.toml` (README "Repository Structure").
- Defaults are **safe and local-first**: lowest optimization level, local-only communication, sensitive output excluded from analytics and logs.
- Users control optimization behavior and safety levels (README "Policy Driven").
- **Every key in this document is Proposed.** README defines the file location and format, not the keys.
- Numeric limits are not invented here. They are `"TBD (Phase 1)"` until measured ([OQ-14](open-questions.md#oq-14)). Until then the key has no default: it is left unset (commented out in `config/default.toml`), and an unset limit is not enforced.
- The schema types, layering and validation live in `limitmenoi-core` module `config/`. That module parses TOML text only; reading files is done by the caller.

## Resolution Order (Proposed)

From lowest to highest precedence:

1. Built-in defaults compiled into the binary (identical to `config/default.toml`).
2. `config/default.toml`.
3. User configuration file: `--config FILE`, or by default `%APPDATA%\limitmenoi\config.toml` on Windows, `~/Library/Application Support/limitmenoi/config.toml` on macOS, and `$XDG_CONFIG_HOME/limitmenoi/config.toml` (else `~/.config/limitmenoi/config.toml`) elsewhere. A missing default file is ignored; a missing `--config` file is an error. `limitmenoi config path` prints the default.
4. Command-line flags (Clap).

Later sources override earlier ones key by key. Policy **exclusions and protections are merged (unioned)**, not overridden, so a later source cannot silently drop a protection. The unioned keys are `policy.exclusions.paths`, `policy.exclusions.commands`, `policy.exclusions.content_kinds`, `policy.exclusions.protected_patterns` and `security.sensitive_patterns`. Every other array is replaced. Built-in `[adapters.<name>]` entries that a source does not mention are kept.

## Schema (Proposed)

### `[service]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `log_level` | string | `"info"` | Tracing verbosity | [Core](subsystems/core.md) |
| `optimization_timeout` | duration string | `"TBD (Phase 1)"` | Maximum time per item before fail-open | [Core](subsystems/core.md) |

### `[transport]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `mode` | enum `"ipc"` \| `"http"` \| `"both"` | `"ipc"` (final choice: [OQ-01](open-questions.md#oq-01)) | Which local transports to start | runtime |
| `http_bind` | string | `"127.0.0.1"` (loopback only) | HTTP listen address | runtime |
| `http_port` | integer | `"TBD (Phase 3)"` | HTTP listen port | runtime |
| `ipc_path` | string | platform default (named pipe on Windows, Unix domain socket elsewhere) | IPC endpoint | runtime |

### `[policy]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `level` | enum `"safe"` \| `"balanced"` \| `"advanced"` | `"safe"` | Optimization level | [Policy Engine](subsystems/policy-engine.md) |

### `[policy.exclusions]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `paths` | array of glob strings | `[]` | Content from these paths is never modified | [Policy Engine](subsystems/policy-engine.md) |
| `commands` | array of patterns | `[]` | Output of these commands is never modified | [Policy Engine](subsystems/policy-engine.md) |
| `content_kinds` | array of `ContentKind` names in snake case (`"terminal_output"`, `"build_log"`, `"test_result"`, `"search_result"`, `"file_content"`, `"context"`) | `[]` | Content kinds passed through unchanged | [Policy Engine](subsystems/policy-engine.md) |
| `protected_patterns` | array of regex strings | `[]` | Lines containing a match are always preserved. A pattern that matches the empty string is rejected (it would protect every line). | [Policy Engine](subsystems/policy-engine.md) |

### `[rules]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `enabled` | array of rule IDs | level-dependent (see [Policy Engine](subsystems/policy-engine.md#behavior-by-policy-level)) | Explicitly enabled rules | [Rule Engine](subsystems/rule-engine.md) |
| `disabled` | array of rule IDs | `[]` | Explicitly disabled rules | [Rule Engine](subsystems/rule-engine.md) |
| `max_output_lines` | integer | `"TBD (Phase 2)"` | Threshold for `limit-output-length` | [Rule Engine](subsystems/rule-engine.md) |

Preservation rules (`preserve-errors-and-paths`, `preserve-test-failures`) cannot be disabled.

The filtering rules in effect are the defaults for the policy level, plus `enabled`, minus `disabled`. Rule IDs are matched without regard to case or surrounding spaces; an unknown ID, or a rule listed in both `enabled` and `disabled`, is rejected at validation.

### `[dedup]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `exact` | bool | `true` | Exact duplicate detection | [Deduplication](subsystems/deduplication-engine.md) |
| `normalized` | bool | `true` | Normalized comparison | [Deduplication](subsystems/deduplication-engine.md) |
| `scope` | enum `"item"` \| `"session"` | `"item"` | Range in which duplicates are detected | [Deduplication](subsystems/deduplication-engine.md) |
| `normalize_paths` | bool | `false` | Treat absolute and relative forms of a path as equal | [Deduplication](subsystems/deduplication-engine.md) |

### `[estimator]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `strategy` | enum `"auto"` \| `"heuristic"` \| `"model"` | `"auto"` | Tokenization strategy ([OQ-05](open-questions.md#oq-05)) | [Token Estimator](subsystems/token-estimator.md) |
| `model` | string | `""` | Model identifier for model-specific tokenization | [Token Estimator](subsystems/token-estimator.md) |

### `[session]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `retention` | duration string | `"7d"` ([OQ-11](open-questions.md#oq-11)) | How long session records are kept | [Session Manager](subsystems/session-manager.md) |
| `store_handoff_metadata` | bool | `true` | Persist context-handoff metadata as references (item IDs, span offsets, fingerprints) — not error text, unless `storage.persist_content = true` | [Session Manager](subsystems/session-manager.md) |

### `[storage]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `data_dir` | path | platform user data directory: `%LOCALAPPDATA%\limitmenoi` (Windows), `~/Library/Application Support/limitmenoi` (macOS), `$XDG_DATA_HOME/limitmenoi` or `~/.local/share/limitmenoi` (Linux) | Location of the SQLite database (`limitmenoi.db`) and local files. Must be an absolute path. | storage |
| `persist_content` | bool | `false` | Whether original/optimized content bodies are stored (metadata only by default) | storage |

### `[analytics]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `enabled` | bool | `true` | Record optimization metrics locally | [Analytics](subsystems/analytics-engine.md) |
| `exclude_sensitive` | bool | `true` | Exclude sensitive command output from analytics | [Analytics](subsystems/analytics-engine.md) |
| `store_command_metadata` | bool | `false` | Store command names and paths with analytics records (arguments are never stored) | [Analytics](subsystems/analytics-engine.md) |
| `retention` | duration string | `"30d"` ([OQ-11](open-questions.md#oq-11)) | How long analytics records are kept | [Analytics](subsystems/analytics-engine.md) |

### `[security]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `allow_network` | bool | `false` | Permits a non-loopback `http_bind`. Must be set explicitly. | [Security](security-and-privacy.md) |
| `auth` | string | `"TBD (Phase 3)"` ([OQ-10](open-questions.md#oq-10)); rejected as an unknown key until then | Local API authentication scheme | [Security](security-and-privacy.md) |
| `sensitive_patterns` | array of regex strings | built-in set (see [Security](security-and-privacy.md#sensitive-output-handling)) | Extra patterns treated as sensitive | [Security](security-and-privacy.md) |
| `max_input_bytes` | integer | `"TBD (Phase 1)"` | Reject or pass through larger inputs | [Security](security-and-privacy.md) |
| `max_concurrent_requests` | integer | `"TBD (Phase 1)"` | Concurrency limit | [Security](security-and-privacy.md) |

### `[logging]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `redact_sensitive` | bool | `true` | Exclude sensitive output from diagnostic logs | [Security](security-and-privacy.md) |
| `format` | enum `"text"` \| `"json"` | `"text"` | Log output format | [Core](subsystems/core.md) |

### `[adapters.<name>]`

| Key | Type | Default | Purpose | Subsystem |
|---|---|---|---|---|
| `enabled` | bool | `false` | Enable this adapter (`opencode`, `claude_code`, `codex`, or a custom name) | [Integrations](../integrations/adapter-interface.md) |
| `policy_level` | enum | inherits `[policy].level` | Per-agent override | [Policy Engine](subsystems/policy-engine.md) |

## Annotated Example

```toml
# config/default.toml — PROPOSED. Keys may change before Phase 1 is complete.

[service]
log_level = "info"
optimization_timeout = "TBD (Phase 1)"   # on timeout: original content returned (fail-open)

[transport]
mode = "ipc"                 # final transport strategy: OQ-01
http_bind = "127.0.0.1"      # loopback only; non-loopback requires security.allow_network = true
http_port = "TBD (Phase 3)"
# ipc_path = platform default (Windows named pipe / Unix domain socket)

[policy]
level = "safe"               # safe | balanced | advanced

[policy.exclusions]
paths = []                   # e.g. ["secrets/**"]
commands = []
content_kinds = []
protected_patterns = []

[rules]
enabled = []                 # empty = defaults for the policy level
disabled = []
max_output_lines = "TBD (Phase 2)"

[dedup]
exact = true
normalized = true
scope = "item"
normalize_paths = false

[estimator]
strategy = "auto"            # results are always labelled as estimates
model = ""

[session]
retention = "7d"             # OQ-11
store_handoff_metadata = true

[storage]
# data_dir = platform-specific user data directory
persist_content = false      # metadata only by default

[analytics]
enabled = true
exclude_sensitive = true
store_command_metadata = false   # command names/paths not stored by default
retention = "30d"            # OQ-11

[security]
allow_network = false
auth = "TBD (Phase 3)"
sensitive_patterns = []      # added to the built-in set
max_input_bytes = "TBD (Phase 1)"
max_concurrent_requests = "TBD (Phase 1)"

[logging]
redact_sensitive = true
format = "text"

[adapters.opencode]
enabled = false

[adapters.claude_code]
enabled = false

[adapters.codex]
enabled = false
```

The `"TBD (…)"` strings are placeholders in this specification. The shipped file contains real values once [OQ-14](open-questions.md#oq-14) is resolved. Retention defaults are set by [OQ-11](open-questions.md#oq-11).

**Duration strings** are an integer followed by one of the units `ms`, `s`, `h` or `d` (for example `"7d"`). Minutes and months are not accepted: `m` could mean either, so a value such as `"1m"` is rejected instead of guessed. This is why the analytics retention is written `"30d"`.

## Validation

Configuration is validated at startup and on reload. Invalid configuration fails with a clear error naming the key. The service never runs with a partially applied configuration. **Proposed** rejections:

- Unknown sections or keys (protects against typos that silently disable a protection).
- An unknown `policy.level` value.
- A non-loopback `transport.http_bind` while `security.allow_network = false`. `http_bind` must be an IP address or `localhost`.
- Attempting to disable a preservation rule (rule IDs are compared without case or surrounding whitespace).
- Invalid regex in `protected_patterns` or `sensitive_patterns`.
- Negative or zero numeric limits, ports and durations.
- A duration string without one of the units above.

`limitmenoi config validate [--config FILE]` runs the same validation without starting the service. Command-line flags implemented so far: `--log-level` and `--policy`.

## Open Questions

- [OQ-01](open-questions.md#oq-01) — transport defaults.
- [OQ-05](open-questions.md#oq-05) — estimator strategies.
- [OQ-10](open-questions.md#oq-10) — authentication scheme.
- [OQ-14](open-questions.md#oq-14) — numeric limits.

## Traceability

| Section in this doc | README section |
|---|---|
| Principles | [Technology Stack](../../README.md#technology-stack) (TOML), [Repository Structure](../../README.md#repository-structure) (`config/default.toml`), [Project Goals](../../README.md#project-goals) |
| Resolution Order (Proposed) | [Technology Stack](../../README.md#technology-stack) (Clap) |
| Schema `[policy]`, `[policy.exclusions]`, `[rules]` | [Policy Engine](../../README.md#7-policy-engine), [Rule Engine](../../README.md#6-rule-engine) |
| Schema `[dedup]`, `[estimator]` | [Deduplication Engine](../../README.md#5-deduplication-engine), [Token Estimator](../../README.md#4-token-estimator) |
| Schema `[session]`, `[storage]`, `[analytics]` | [Session Manager](../../README.md#8-session-manager), [Analytics Engine](../../README.md#9-analytics-engine), [Security and Privacy](../../README.md#security-and-privacy) |
| Schema `[transport]`, `[security]`, `[logging]` | [Communication](../../README.md#communication), [Security and Privacy](../../README.md#security-and-privacy) |
| Schema `[adapters.<name>]` | [Planned Integrations](../../README.md#planned-integrations) |
| Validation | [Security and Privacy](../../README.md#security-and-privacy) (input validation) |
