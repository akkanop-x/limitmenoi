//! Command-line arguments and configuration loading.
//!
//! Configuration layers, lowest precedence first (configuration.md):
//! built-in defaults, the shipped `config/default.toml` (embedded at build
//! time), the user configuration file, then command-line flags.

use std::fmt;
use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand, ValueEnum};
use limitmenoi_core::SessionId;
use limitmenoi_core::config::{Config, ConfigError, ConfigLayer};
use limitmenoi_core::session::PurgeFilter;
use limitmenoi_storage::database::{Database, PurgeReport};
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
    /// Manage stored session data.
    #[command(subcommand)]
    Data(DataCommand),
}

/// `limitmenoi data ...`
#[derive(Debug, Subcommand)]
pub enum DataCommand {
    /// Delete stored sessions and their item records. Stop the service
    /// first: a running service records new items for sessions it already
    /// knows.
    Purge(PurgeArgs),
    /// Print the database path.
    Path(ConfigArgs),
}

/// `limitmenoi data purge` arguments.
#[derive(Debug, Args)]
pub struct PurgeArgs {
    /// Delete every session.
    #[arg(long, conflicts_with = "session", required_unless_present = "session")]
    pub all: bool,
    /// Delete one session, by its identifier (for example `claude_code:abc`).
    #[arg(long, value_name = "ID", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub session: Option<String>,
    /// Where configuration comes from (for `storage.data_dir`).
    #[command(flatten)]
    pub config: ConfigArgs,
}

impl PurgeArgs {
    /// What to delete.
    pub fn filter(&self) -> PurgeFilter {
        match &self.session {
            Some(id) => PurgeFilter::Session(SessionId::new(id.clone())),
            None => PurgeFilter::All,
        }
    }
}

/// What `limitmenoi data purge` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurgeOutcome {
    /// No database exists at the path; nothing was created.
    NoDatabase,
    /// The database was purged.
    Purged(PurgeReport),
}

/// Deletes the sessions `filter` selects from the database at `path`. A
/// missing database holds nothing and is not created. An error checking
/// for it (for example, permission denied) is reported, not treated as
/// missing.
pub fn purge_database(path: &Path, filter: &PurgeFilter) -> Result<PurgeOutcome, String> {
    let exists = path
        .try_exists()
        .map_err(|error| format!("cannot check {}: {error}", path.display()))?;
    if !exists {
        return Ok(PurgeOutcome::NoDatabase);
    }
    let mut db = Database::open(path).map_err(|error| error.to_string())?;
    db.purge_with_report(filter)
        .map(PurgeOutcome::Purged)
        .map_err(|error| format!("cannot purge {}: {error}", path.display()))
}

/// The message `limitmenoi data purge` prints for `outcome`.
pub fn purge_message(path: &Path, outcome: PurgeOutcome) -> String {
    let path = path.display();
    match outcome {
        PurgeOutcome::NoDatabase => format!("no database at {path}; nothing to delete"),
        PurgeOutcome::Purged(report) => {
            let mut message = format!(
                "deleted {} session(s) and their item records from {path}",
                report.deleted
            );
            if !report.log_cleared {
                message.push_str(
                    "\nwarning: the database is in use (is the service running?), so copies of \
                     deleted records may remain in its write-ahead log, and the service may \
                     record new items for sessions it knows. Stop the service and run this \
                     command again for a complete purge.",
                );
            }
            message
        }
    }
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

    #[test]
    fn parses_data_purge_for_all_or_one_session() {
        let all = Cli::try_parse_from(["limitmenoi", "data", "purge", "--all"]).unwrap();
        let Command::Data(DataCommand::Purge(all)) = all.command else {
            panic!("expected data purge");
        };
        assert_eq!(all.filter(), PurgeFilter::All);

        let one =
            Cli::try_parse_from(["limitmenoi", "data", "purge", "--session", "codex:42"]).unwrap();
        let Command::Data(DataCommand::Purge(one)) = one.command else {
            panic!("expected data purge");
        };
        assert_eq!(
            one.filter(),
            PurgeFilter::Session(limitmenoi_core::SessionId::new("codex:42"))
        );
    }

    #[test]
    fn data_purge_needs_exactly_one_target() {
        assert!(Cli::try_parse_from(["limitmenoi", "data", "purge"]).is_err());
        assert!(
            Cli::try_parse_from(["limitmenoi", "data", "purge", "--all", "--session", "x"])
                .is_err()
        );
        assert!(Cli::try_parse_from(["limitmenoi", "data", "purge", "--session", ""]).is_err());
    }

    #[test]
    fn purging_a_missing_database_deletes_nothing_and_creates_nothing() {
        let dir = std::env::temp_dir()
            .join("limitmenoi-cli-tests")
            .join(format!("purge-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("limitmenoi.db");

        let outcome = purge_database(&path, &PurgeFilter::All);

        assert_eq!(outcome, Ok(PurgeOutcome::NoDatabase));
        assert!(!dir.exists());
        let message = purge_message(&path, PurgeOutcome::NoDatabase);
        assert!(message.contains("no database at"), "{message}");
        assert!(message.contains("purge-missing"), "{message}");
    }

    #[test]
    fn the_purge_message_names_the_database_and_warns_when_the_log_was_kept() {
        let path = std::env::temp_dir().join("named").join("limitmenoi.db");
        let report = |log_cleared| {
            PurgeOutcome::Purged(PurgeReport {
                deleted: 2,
                log_cleared,
            })
        };

        let clean = purge_message(&path, report(true));
        assert!(clean.contains("deleted 2 session(s)"), "{clean}");
        assert!(clean.contains(&path.display().to_string()), "{clean}");
        assert!(!clean.contains("warning"), "{clean}");

        let busy = purge_message(&path, report(false));
        assert!(busy.contains("warning"), "{busy}");
        assert!(busy.contains("Stop the service"), "{busy}");
    }

    #[test]
    fn purging_deletes_the_selected_sessions() {
        use limitmenoi_core::SessionId;
        use limitmenoi_core::session::{SessionRecord, SessionStore, Timestamp};
        use limitmenoi_storage::database::Database;

        let dir = std::env::temp_dir()
            .join("limitmenoi-cli-tests")
            .join(format!("purge-some-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("limitmenoi.db");
        {
            let mut db = Database::open(&path).unwrap();
            for id in ["a:1", "a:2", "a:3"] {
                let record = SessionRecord::new(SessionId::new(id), Timestamp::now());
                db.save_session(&record).unwrap();
            }
        }

        let one = PurgeFilter::Session(SessionId::new("a:1"));
        let deleted = |filter| match purge_database(&path, filter) {
            Ok(PurgeOutcome::Purged(report)) => report.deleted,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(deleted(&one), 1);
        assert_eq!(deleted(&PurgeFilter::All), 2);
        assert!(
            Database::open(&path)
                .unwrap()
                .load_sessions()
                .unwrap()
                .is_empty()
        );
    }
}
