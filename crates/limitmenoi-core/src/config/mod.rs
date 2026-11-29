//! Configuration schema, layering and validation.
//!
//! See `docs/architecture/configuration.md`. This module only parses and
//! validates TOML text; reading files is the caller's job, so the Core stays
//! free of I/O.

mod duration;

use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;
use std::path::PathBuf;

use serde::Deserialize;

pub use duration::{ConfigDuration, DurationParseError};

use crate::model::{ContentKind, PolicyLevel};

/// Rule IDs that can never be disabled (`rule-engine.md`).
pub const PRESERVATION_RULES: [&str; 2] = ["preserve-errors-and-paths", "preserve-test-failures"];

/// Array keys that later layers extend instead of replacing, so a later
/// source cannot silently drop a protection.
const UNION_KEYS: [&str; 5] = [
    "policy.exclusions.paths",
    "policy.exclusions.commands",
    "policy.exclusions.content_kinds",
    "policy.exclusions.protected_patterns",
    "security.sensitive_patterns",
];

/// One configuration source, lowest precedence first when layering.
#[derive(Debug, Clone, Copy)]
pub struct ConfigLayer<'a> {
    /// Name used in error messages (for example a file path or `"--flags"`).
    pub name: &'a str,
    /// TOML text.
    pub toml: &'a str,
}

/// Why configuration was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// A source is not valid TOML or does not match the schema.
    Parse {
        /// Name of the source.
        source: String,
        /// Parser message, including the location.
        message: String,
    },
    /// The merged configuration violates a rule.
    Invalid {
        /// Dotted key path of the offending value.
        key: String,
        /// What is wrong.
        message: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { source, message } => write!(f, "{source}: {message}"),
            Self::Invalid { key, message } => write!(f, "invalid `{key}`: {message}"),
        }
    }
}

impl std::error::Error for ConfigError {}

fn invalid(key: impl Into<String>, message: impl Into<String>) -> ConfigError {
    ConfigError::Invalid {
        key: key.into(),
        message: message.into(),
    }
}

/// The full LimitMeNoi configuration.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// `[service]`
    pub service: ServiceConfig,
    /// `[transport]`
    pub transport: TransportConfig,
    /// `[policy]`
    pub policy: PolicyConfig,
    /// `[rules]`
    pub rules: RulesConfig,
    /// `[dedup]`
    pub dedup: DedupConfig,
    /// `[estimator]`
    pub estimator: EstimatorConfig,
    /// `[session]`
    pub session: SessionConfig,
    /// `[storage]`
    pub storage: StorageConfig,
    /// `[analytics]`
    pub analytics: AnalyticsConfig,
    /// `[security]`
    pub security: SecurityConfig,
    /// `[logging]`
    pub logging: LoggingConfig,
    /// `[adapters.<name>]`
    pub adapters: BTreeMap<String, AdapterConfig>,
}

impl Default for Config {
    fn default() -> Self {
        let adapters = ["claude_code", "codex", "opencode"]
            .into_iter()
            .map(|name| (name.to_string(), AdapterConfig::default()))
            .collect();
        Self {
            service: ServiceConfig::default(),
            transport: TransportConfig::default(),
            policy: PolicyConfig::default(),
            rules: RulesConfig::default(),
            dedup: DedupConfig::default(),
            estimator: EstimatorConfig::default(),
            session: SessionConfig::default(),
            storage: StorageConfig::default(),
            analytics: AnalyticsConfig::default(),
            security: SecurityConfig::default(),
            logging: LoggingConfig::default(),
            adapters,
        }
    }
}

/// Tracing verbosity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// `"trace"`: everything, including per-stage detail.
    Trace,
    /// `"debug"`: diagnostic detail.
    Debug,
    /// `"info"`: normal operation. The default.
    #[default]
    Info,
    /// `"warn"`: problems that were handled, such as pass-throughs.
    Warn,
    /// `"error"`: failures only.
    Error,
}

/// `[service]`
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServiceConfig {
    /// Tracing verbosity.
    pub log_level: LogLevel,
    /// Maximum time per item before fail-open. `None` until a default is
    /// measured (OQ-14).
    pub optimization_timeout: Option<ConfigDuration>,
}

/// Which local transports to start (final strategy: OQ-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransportMode {
    /// `"ipc"`: local IPC only. The default.
    #[default]
    Ipc,
    /// `"http"`: local HTTP API only.
    Http,
    /// `"both"`: IPC and HTTP.
    Both,
}

/// `[transport]`
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TransportConfig {
    /// Which transports to start.
    pub mode: TransportMode,
    /// HTTP listen address (an IP address or `localhost`).
    pub http_bind: String,
    /// HTTP listen port. `None` until decided in Phase 3.
    pub http_port: Option<u16>,
    /// IPC endpoint. `None` means the platform default.
    pub ipc_path: Option<String>,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            mode: TransportMode::default(),
            http_bind: "127.0.0.1".to_string(),
            http_port: None,
            ipc_path: None,
        }
    }
}

/// `[policy]`
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PolicyConfig {
    /// Optimization level.
    pub level: PolicyLevel,
    /// Content that is never modified.
    pub exclusions: Exclusions,
}

/// `[policy.exclusions]`. Merged across layers (union), never replaced.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Exclusions {
    /// Glob patterns of paths whose content is never modified.
    pub paths: Vec<String>,
    /// Patterns of commands whose output is never modified.
    pub commands: Vec<String>,
    /// Content kinds passed through unchanged.
    pub content_kinds: Vec<ContentKind>,
    /// Regexes of spans that are always preserved.
    pub protected_patterns: Vec<String>,
}

/// `[rules]`
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RulesConfig {
    /// Rule IDs added to the defaults for the policy level.
    pub enabled: Vec<String>,
    /// Explicitly disabled rule IDs.
    pub disabled: Vec<String>,
    /// Threshold for `limit-output-length`. `None` until measured (Phase 2).
    pub max_output_lines: Option<u64>,
}

/// Range in which duplicates are detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DedupScope {
    /// `"item"`: duplicates within one item. The default.
    #[default]
    Item,
    /// `"session"`: duplicates across a session.
    Session,
}

/// `[dedup]`
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DedupConfig {
    /// Exact duplicate detection.
    pub exact: bool,
    /// Normalized comparison.
    pub normalized: bool,
    /// Detection range.
    pub scope: DedupScope,
    /// Treat absolute and relative forms of a path as equal.
    pub normalize_paths: bool,
}

impl Default for DedupConfig {
    fn default() -> Self {
        Self {
            exact: true,
            normalized: true,
            scope: DedupScope::Item,
            normalize_paths: false,
        }
    }
}

/// Tokenization strategy (OQ-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstimatorStrategy {
    /// `"auto"`: model-compatible tokenizer when available, else heuristic.
    #[default]
    Auto,
    /// `"heuristic"`: approximation without a tokenizer.
    Heuristic,
    /// `"model"`: the tokenizer for `estimator.model`.
    Model,
}

/// `[estimator]`
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EstimatorConfig {
    /// Tokenization strategy.
    pub strategy: EstimatorStrategy,
    /// Model identifier for model-specific tokenization.
    pub model: String,
}

/// `[session]`
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SessionConfig {
    /// How long session records are kept (OQ-11).
    pub retention: ConfigDuration,
    /// Persist handoff metadata as references.
    pub store_handoff_metadata: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            retention: ConfigDuration::from_days(7),
            store_handoff_metadata: true,
        }
    }
}

/// `[storage]`
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageConfig {
    /// Data directory. `None` means the platform user data directory.
    pub data_dir: Option<PathBuf>,
    /// Whether content bodies are stored (metadata only by default).
    pub persist_content: bool,
}

/// `[analytics]`
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AnalyticsConfig {
    /// Record optimization metrics locally.
    pub enabled: bool,
    /// Exclude sensitive output from analytics.
    pub exclude_sensitive: bool,
    /// Store command names and paths (never arguments).
    pub store_command_metadata: bool,
    /// How long analytics records are kept (OQ-11).
    pub retention: ConfigDuration,
}

impl Default for AnalyticsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            exclude_sensitive: true,
            store_command_metadata: false,
            retention: ConfigDuration::from_days(30),
        }
    }
}

/// `[security]`. The authentication key arrives with OQ-10.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SecurityConfig {
    /// Permits a non-loopback `transport.http_bind`.
    pub allow_network: bool,
    /// Extra regexes treated as sensitive. Merged across layers (union).
    pub sensitive_patterns: Vec<String>,
    /// Larger inputs are passed through unprocessed. `None` until measured
    /// (OQ-14).
    pub max_input_bytes: Option<u64>,
    /// Concurrency limit. `None` until measured (OQ-14).
    pub max_concurrent_requests: Option<u64>,
}

/// Log output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    /// `"text"`: human-readable lines. The default.
    #[default]
    Text,
    /// `"json"`: one JSON object per line.
    Json,
}

/// `[logging]`
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoggingConfig {
    /// Exclude sensitive output from diagnostic logs.
    pub redact_sensitive: bool,
    /// Log output format.
    pub format: LogFormat,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            redact_sensitive: true,
            format: LogFormat::Text,
        }
    }
}

/// `[adapters.<name>]`
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AdapterConfig {
    /// Enable this adapter.
    pub enabled: bool,
    /// Per-agent policy level. `None` inherits `[policy].level`.
    pub policy_level: Option<PolicyLevel>,
}

impl Config {
    /// Parses and validates a single TOML source on top of the built-in
    /// defaults.
    pub fn from_toml(name: &str, toml: &str) -> Result<Self, ConfigError> {
        Self::from_layers(&[ConfigLayer { name, toml }])
    }

    /// Merges `layers` (lowest precedence first) over the built-in defaults
    /// and validates the result. Later layers override earlier ones key by
    /// key, except exclusions and sensitive patterns, which are unioned.
    pub fn from_layers(layers: &[ConfigLayer<'_>]) -> Result<Self, ConfigError> {
        let mut merged = toml::Table::new();
        for layer in layers {
            let parse_err = |e: toml::de::Error| ConfigError::Parse {
                source: layer.name.to_string(),
                message: e.to_string(),
            };
            // Checking each layer against the schema on its own gives errors
            // that point at the right source, line and key.
            toml::from_str::<Config>(layer.toml).map_err(parse_err)?;
            let table = toml::from_str::<toml::Table>(layer.toml).map_err(parse_err)?;
            merge(&mut merged, table, "");
        }
        let mut config: Config =
            toml::Value::Table(merged)
                .try_into()
                .map_err(|e: toml::de::Error| ConfigError::Parse {
                    source: "merged configuration".to_string(),
                    message: e.to_string(),
                })?;
        // A map replaces its default wholesale in serde; keep the built-in
        // adapter entries a layer did not mention.
        for (name, adapter) in Config::default().adapters {
            config.adapters.entry(name).or_insert(adapter);
        }
        config.validate()?;
        Ok(config)
    }

    /// Checks the rules in `configuration.md` → Validation.
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.validate_bind()?;
        self.validate_storage()?;
        self.validate_rules()?;
        self.validate_patterns()?;
        self.validate_limits()
    }

    /// `http_bind` must be loopback unless `security.allow_network` is set.
    fn validate_bind(&self) -> Result<(), ConfigError> {
        let bind = self.transport.http_bind.as_str();
        let loopback = match bind {
            "localhost" => true,
            _ => bind
                .parse::<IpAddr>()
                .map_err(|_| {
                    invalid(
                        "transport.http_bind",
                        format!("{bind:?} is not an IP address or \"localhost\""),
                    )
                })?
                .is_loopback(),
        };
        if !loopback && !self.security.allow_network {
            return Err(invalid(
                "transport.http_bind",
                format!(
                    "{bind:?} is not a loopback address; set security.allow_network = true \
                     to listen on the network"
                ),
            ));
        }
        Ok(())
    }

    /// `storage.data_dir` must be absolute: the service and `limitmenoi data`
    /// commands may run from different working directories and would
    /// otherwise use different databases.
    fn validate_storage(&self) -> Result<(), ConfigError> {
        match &self.storage.data_dir {
            Some(dir) if !dir.is_absolute() => Err(invalid(
                "storage.data_dir",
                format!("{} is not an absolute path", dir.display()),
            )),
            _ => Ok(()),
        }
    }

    /// Preservation rules cannot be disabled; every ID must name a rule in
    /// the catalogue; no rule may be both enabled and disabled. IDs are
    /// compared without case or surrounding whitespace so a variant spelling
    /// cannot slip through.
    fn validate_rules(&self) -> Result<(), ConfigError> {
        use crate::rules::RuleId;
        let disabled_preservation = self.rules.disabled.iter().find(|r| {
            let r = r.trim();
            PRESERVATION_RULES.iter().any(|p| p.eq_ignore_ascii_case(r))
        });
        if let Some(rule) = disabled_preservation {
            return Err(invalid(
                "rules.disabled",
                format!("preservation rule {rule:?} cannot be disabled"),
            ));
        }
        for (key, names) in [
            ("rules.enabled", &self.rules.enabled),
            ("rules.disabled", &self.rules.disabled),
        ] {
            if let Some(name) = names.iter().find(|n| RuleId::from_config(n).is_none()) {
                return Err(invalid(key, format!("{name:?} is not a known rule")));
            }
        }
        let both = self.rules.enabled.iter().find(|e| {
            self.rules
                .disabled
                .iter()
                .any(|d| RuleId::from_config(d) == RuleId::from_config(e))
        });
        match both {
            Some(rule) => Err(invalid(
                "rules.enabled",
                format!("rule {rule:?} is both enabled and disabled"),
            )),
            None => Ok(()),
        }
    }

    /// Configured regexes must compile; sensitive patterns must also not
    /// match the empty string.
    fn validate_patterns(&self) -> Result<(), ConfigError> {
        let protected = &self.policy.exclusions.protected_patterns;
        for (i, pattern) in protected.iter().enumerate() {
            regex::Regex::new(pattern).map_err(|e| {
                invalid(
                    format!("policy.exclusions.protected_patterns[{i}]"),
                    e.to_string(),
                )
            })?;
        }
        for (i, pattern) in self.security.sensitive_patterns.iter().enumerate() {
            crate::sensitive::compile_user_pattern(pattern)
                .map_err(|message| invalid(format!("security.sensitive_patterns[{i}]"), message))?;
        }
        Ok(())
    }

    /// Numeric limits, ports and durations must be greater than zero.
    fn validate_limits(&self) -> Result<(), ConfigError> {
        let numbers = [
            ("security.max_input_bytes", self.security.max_input_bytes),
            (
                "security.max_concurrent_requests",
                self.security.max_concurrent_requests,
            ),
            ("rules.max_output_lines", self.rules.max_output_lines),
            (
                "transport.http_port",
                self.transport.http_port.map(u64::from),
            ),
        ];
        let durations = [
            (
                "service.optimization_timeout",
                self.service.optimization_timeout,
            ),
            ("session.retention", Some(self.session.retention)),
            ("analytics.retention", Some(self.analytics.retention)),
        ];
        let zero = numbers
            .iter()
            .find(|(_, v)| *v == Some(0))
            .map(|(k, _)| *k)
            .or_else(|| {
                durations
                    .iter()
                    .find(|(_, v)| v.is_some_and(ConfigDuration::is_zero))
                    .map(|(k, _)| *k)
            });
        match zero {
            Some(key) => Err(invalid(key, "must be greater than zero")),
            None => Ok(()),
        }
    }
}

/// Deep-merges `layer` into `base`. Tables merge recursively; arrays listed in
/// [`UNION_KEYS`] are extended and kept free of duplicates; anything else is replaced.
fn merge(base: &mut toml::Table, layer: toml::Table, path: &str) {
    for (key, value) in layer {
        let full = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        let value = match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(b)), toml::Value::Table(t)) => {
                merge(b, t, &full);
                continue;
            }
            (Some(toml::Value::Array(b)), toml::Value::Array(a))
                if UNION_KEYS.contains(&full.as_str()) =>
            {
                extend_unique(b, a);
                continue;
            }
            (None, toml::Value::Array(a)) if UNION_KEYS.contains(&full.as_str()) => {
                let mut unique = Vec::with_capacity(a.len());
                extend_unique(&mut unique, a);
                toml::Value::Array(unique)
            }
            (None, toml::Value::Table(t)) => {
                // Merge into an empty table so the rules above also apply to
                // the first layer that introduces this table.
                let mut fresh = toml::Table::new();
                merge(&mut fresh, t, &full);
                toml::Value::Table(fresh)
            }
            (_, value) => value,
        };
        base.insert(key, value);
    }
}

/// Appends the items of `new` that `base` does not already contain.
fn extend_unique(base: &mut Vec<toml::Value>, new: Vec<toml::Value>) {
    for item in new {
        if !base.contains(&item) {
            base.push(item);
        }
    }
}

#[cfg(test)]
mod tests;
