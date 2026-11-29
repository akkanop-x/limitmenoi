//! Command-line arguments and configuration loading.
//!
//! Configuration layers, lowest precedence first (configuration.md):
//! built-in defaults, the shipped `config/default.toml` (embedded at build
//! time), the user configuration file, then command-line flags.

use std::fmt;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use limitmenoi_core::config::{Config, ConfigError, ConfigLayer};
use limitmenoi_storage::filesystem::{self, ReadError};

/// The shipped defaults, identical to the built-in defaults.
const DEFAULT_TOML: &str = include_str!("../../../config/default.toml");

/// LimitMeNoi: local token and context optimization for AI coding agents.
#[derive(Debug, Parser)]
#[command(name = "limitmenoi", version)]
pub struct Cli {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// Top-level commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the service in the foreground until Ctrl-C (SIGHUP reloads the
    /// configuration on Unix).
    Start(ConfigArgs),
    /// Inspect or check the configuration.
    #[command(subcommand)]
    Config(ConfigCommand),
}

/// `limitmenoi config ...`
#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Load and validate the configuration without starting the service.
    Validate(ConfigArgs),
    /// Print the default user configuration file path.
    Path,
}

/// Where configuration comes from.
#[derive(Debug, Clone, Default, Args)]
pub struct ConfigArgs {
    /// User configuration file. Default: the platform configuration
    /// directory (see `limitmenoi config path`); a missing default file is
    /// ignored, a missing explicit file is an error.
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,
    /// Override `service.log_level`.
    #[arg(long, value_enum)]
    pub log_level: Option<LogLevelArg>,
    /// Override `policy.level`.
    #[arg(long, value_enum)]
    pub policy: Option<PolicyArg>,
}

/// `--log-level` values.
#[derive(Debug, Clone, Copy, ValueEnum)]
#[allow(missing_docs)] // Variant names are the documented config values.
pub enum LogLevelArg {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

/// `--policy` values.
#[derive(Debug, Clone, Copy, ValueEnum)]
#[allow(missing_docs)] // Variant names are the documented config values.
pub enum PolicyArg {
    Safe,
    Balanced,
    Advanced,
}

/// Why configuration could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    /// A configuration file could not be read.
    Read(ReadError),
    /// The configuration is invalid.
    Config(ConfigError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "{e}"),
            Self::Config(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// The command-line flags as a TOML layer (empty when no flag is given).
/// Values come from closed enums, so no escaping is needed.
pub fn flags_layer(args: &ConfigArgs) -> String {
    let mut toml = String::new();
    if let Some(level) = args.log_level {
        let value = level.to_possible_value().map(|v| v.get_name().to_owned());
        toml.push_str(&format!(
            "[service]\nlog_level = \"{}\"\n",
            value.unwrap_or_default()
        ));
    }
    if let Some(policy) = args.policy {
        let value = policy.to_possible_value().map(|v| v.get_name().to_owned());
        toml.push_str(&format!(
            "[policy]\nlevel = \"{}\"\n",
            value.unwrap_or_default()
        ));
    }
    toml
}

/// Loads and validates the configuration for `args`. `default_path` is the
/// platform default user file, used when `--config` is not given.
pub fn load_config(args: &ConfigArgs, default_path: Option<PathBuf>) -> Result<Config, LoadError> {
    let (user_path, optional) = match &args.config {
        Some(path) => (Some(path.clone()), false),
        None => (default_path, true),
    };
    let user = match &user_path {
        Some(path) => filesystem::read_config_file(path, optional).map_err(LoadError::Read)?,
        None => None,
    };
    let user_name = user_path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let flags = flags_layer(args);

    let mut layers = vec![ConfigLayer {
        name: "config/default.toml (built in)",
        toml: DEFAULT_TOML,
    }];
    if let Some(text) = &user {
        layers.push(ConfigLayer {
            name: &user_name,
            toml: text,
        });
    }
    layers.push(ConfigLayer {
        name: "command-line flags",
        toml: &flags,
    });
    Config::from_layers(&layers).map_err(LoadError::Config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use limitmenoi_core::PolicyLevel;
    use limitmenoi_core::config::LogLevel;

    fn scratch_file(test: &str, contents: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("limitmenoi-cli-tests")
            .join(format!("{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, contents).unwrap();
        path
    }

    fn args(config: Option<PathBuf>) -> ConfigArgs {
        ConfigArgs {
            config,
            ..ConfigArgs::default()
        }
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_start_with_flags() {
        let cli = Cli::try_parse_from([
            "limitmenoi",
            "start",
            "--config",
            "c.toml",
            "--log-level",
            "debug",
            "--policy",
            "balanced",
        ])
        .unwrap();

        let Command::Start(a) = cli.command else {
            panic!("expected start");
        };
        assert_eq!(a.config, Some(PathBuf::from("c.toml")));
        assert!(matches!(a.log_level, Some(LogLevelArg::Debug)));
        assert!(matches!(a.policy, Some(PolicyArg::Balanced)));
    }

    #[test]
    fn rejects_unknown_policy_value() {
        assert!(Cli::try_parse_from(["limitmenoi", "start", "--policy", "max"]).is_err());
    }

    #[test]
    fn no_user_file_gives_shipped_defaults() {
        let config = load_config(&args(None), None).unwrap();

        assert_eq!(config, Config::default());
    }

    #[test]
    fn missing_default_user_file_is_ignored() {
        let absent = std::env::temp_dir().join("limitmenoi-cli-tests-absent.toml");

        assert_eq!(
            load_config(&args(None), Some(absent)).unwrap(),
            Config::default()
        );
    }

    #[test]
    fn missing_explicit_file_is_an_error() {
        let absent = std::env::temp_dir().join("limitmenoi-cli-tests-absent.toml");

        assert!(matches!(
            load_config(&args(Some(absent)), None),
            Err(LoadError::Read(_))
        ));
    }

    #[test]
    fn user_file_overrides_defaults_and_flags_override_the_file() {
        let path = scratch_file(
            "layers",
            "[policy]\nlevel = \"balanced\"\n[service]\nlog_level = \"warn\"\n",
        );
        let from_file = load_config(&args(None), Some(path.clone())).unwrap();
        assert_eq!(from_file.policy.level, PolicyLevel::Balanced);
        assert_eq!(from_file.service.log_level, LogLevel::Warn);

        let with_flag = ConfigArgs {
            config: Some(path),
            policy: Some(PolicyArg::Advanced),
            log_level: None,
        };
        let config = load_config(&with_flag, None).unwrap();
        assert_eq!(config.policy.level, PolicyLevel::Advanced);
        assert_eq!(
            config.service.log_level,
            LogLevel::Warn,
            "unflagged keys keep the file value"
        );
    }

    #[test]
    fn invalid_user_file_is_reported_with_its_path() {
        let path = scratch_file("invalid", "[policy]\nlevel = \"nope\"\n");

        let err = load_config(&args(Some(path)), None).unwrap_err();

        assert!(matches!(err, LoadError::Config(_)));
        assert!(err.to_string().contains("config.toml"), "{err}");
    }

    #[test]
    fn flags_layer_is_empty_without_flags() {
        assert_eq!(flags_layer(&ConfigArgs::default()), "");
    }
}
