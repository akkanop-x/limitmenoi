//! Diagnostic logging setup.
//!
//! Content bodies are never logged (see `core.md` -> Logging & Error
//! Handling). Every field value of every event and span passes through the
//! [`SensitiveDetector`](limitmenoi_core::sensitive::SensitiveDetector)
//! *before* it is escaped and written, unless
//! `logging.redact_sensitive = false`. This protects metadata such as
//! commands and paths.

mod format;

use std::fmt;
use std::io;
use std::sync::Arc;

use limitmenoi_core::config::{Config, LogFormat, LogLevel};
use limitmenoi_core::sensitive::{InvalidPattern, SensitiveDetector};
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::fmt::MakeWriter;

use format::{JsonFields, JsonFormat, Redactor, TextFields, TextFormat};

/// Why logging could not be set up.
#[derive(Debug)]
pub enum LoggingError {
    /// A `security.sensitive_patterns` entry does not compile.
    InvalidPattern(InvalidPattern),
    /// A global subscriber was already installed.
    AlreadyInitialized,
}

impl fmt::Display for LoggingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPattern(e) => write!(f, "invalid sensitive pattern: {e}"),
            Self::AlreadyInitialized => f.write_str("logging is already initialized"),
        }
    }
}

impl std::error::Error for LoggingError {}

/// Installs the global subscriber, writing to stderr.
pub fn init(config: &Config) -> Result<(), LoggingError> {
    let subscriber = subscriber(config, io::stderr)?;
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|_| LoggingError::AlreadyInitialized)?;
    install_panic_hook();
    Ok(())
}

/// Replaces the default panic hook, which prints the panic message to stderr
/// outside the redacting formatter. A message can quote content (a failed
/// string slice embeds part of the string), so only the location is logged.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        tracing::error!(%location, "panicked (message withheld: it may contain content)");
    }));
}

/// Builds a subscriber for `config` that writes through `make_writer`.
pub fn subscriber<W>(
    config: &Config,
    make_writer: W,
) -> Result<Box<dyn Subscriber + Send + Sync>, LoggingError>
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let detector = if config.logging.redact_sensitive {
        let detector = SensitiveDetector::new(&config.security.sensitive_patterns)
            .map_err(LoggingError::InvalidPattern)?;
        Some(Arc::new(detector))
    } else {
        None
    };
    let redactor = Redactor(detector);
    let builder = tracing_subscriber::fmt()
        .with_max_level(level_filter(config.service.log_level))
        .with_writer(make_writer);
    Ok(match config.logging.format {
        LogFormat::Text => Box::new(
            builder
                .fmt_fields(TextFields(redactor.clone()))
                .event_format(TextFormat(redactor))
                .finish(),
        ),
        LogFormat::Json => Box::new(
            builder
                .fmt_fields(JsonFields(redactor.clone()))
                .event_format(JsonFormat(redactor))
                .finish(),
        ),
    })
}

fn level_filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Trace => LevelFilter::TRACE,
        LogLevel::Debug => LevelFilter::DEBUG,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Error => LevelFilter::ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::Mutex;

    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);

    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn capture(toml: &str, f: impl FnOnce()) -> String {
        let config = Config::from_toml("test.toml", toml).unwrap();
        let buf = Buf::default();
        let writer = buf.clone();
        let sub = subscriber(&config, move || writer.clone()).unwrap();
        // tracing caches callsite interest process-wide; a test that hit a
        // callsite with no subscriber may have cached it as disabled. Run
        // captures one at a time and rebuild the cache under this subscriber.
        static CAPTURE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _serial = CAPTURE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tracing::subscriber::with_default(sub, || {
            tracing::callsite::rebuild_interest_cache();
            f()
        });
        String::from_utf8(buf.0.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn redacts_sensitive_metadata_by_default() {
        let logs = capture("", || {
            tracing::warn!(command = "deploy --token=abc123secret", "command failed");
            tracing::info!("using DATABASE_URL=postgres://u:pw999@db/x");
        });

        assert!(logs.contains("command failed"), "{logs}");
        assert!(!logs.contains("abc123secret"), "{logs}");
        assert!(!logs.contains("pw999"), "{logs}");
        assert!(logs.contains("[REDACTED]"), "{logs}");
    }

    #[test]
    fn redacts_in_json_format() {
        let logs = capture("[logging]\nformat = \"json\"\n", || {
            tracing::warn!(command = "export API_TOKEN=abc123secret", "command failed");
        });

        assert!(logs.trim_start().starts_with('{'), "{logs}");
        assert!(!logs.contains("abc123secret"), "{logs}");
    }

    #[test]
    fn applies_user_sensitive_patterns() {
        let logs = capture(
            "[security]\nsensitive_patterns = [\"ACME-[0-9]+\"]\n",
            || tracing::warn!(ticket = "ACME-1234", "lookup"),
        );

        assert!(!logs.contains("ACME-1234"), "{logs}");
    }

    #[test]
    fn redaction_can_be_disabled_explicitly() {
        let logs = capture("[logging]\nredact_sensitive = false\n", || {
            tracing::warn!("API_TOKEN=visible-on-purpose");
        });

        assert!(logs.contains("visible-on-purpose"), "{logs}");
    }

    #[test]
    fn respects_log_level() {
        let logs = capture("[service]\nlog_level = \"warn\"\n", || {
            tracing::info!("info-line");
            tracing::warn!("warn-line");
        });

        assert!(!logs.contains("info-line"), "{logs}");
        assert!(logs.contains("warn-line"), "{logs}");
    }

    #[test]
    fn every_level_maps() {
        for level in ["trace", "debug", "info", "warn", "error"] {
            let logs = capture(&format!("[service]\nlog_level = \"{level}\"\n"), || {
                tracing::error!("always");
            });
            assert!(logs.contains("always"), "{level}: {logs}");
        }
    }

    // --- cases raised by the ECC rust and security reviews of PR #6 ---

    fn json_lines(logs: &str) -> Vec<serde_json::Value> {
        logs.lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("invalid JSON {l:?}: {e}")))
            .collect()
    }

    #[test]
    fn json_output_stays_valid_after_redaction() {
        let logs = capture("[logging]\nformat = \"json\"\n", || {
            let _s = tracing::info_span!("s", token_arg = "TOKEN=x").entered();
            tracing::warn!(error = "bad token=abc123", "stage failed");
            tracing::warn!(cmd = r#"deploy --token="quoted secret2" x"#, "run");
            tracing::warn!(body = r#"{"password":"jsonsecret1"}"#, "post");
        });

        let lines = json_lines(&logs);
        assert_eq!(lines.len(), 3, "{logs}");
        assert_eq!(lines[0]["level"], "WARN");
        assert_eq!(lines[0]["fields"]["message"], "stage failed");
        assert_eq!(lines[0]["fields"]["error"], "bad token=[REDACTED]");
        for secret in ["abc123", "secret2", "jsonsecret1", "TOKEN=x"] {
            assert!(!logs.contains(secret), "{secret:?} leaked: {logs}");
        }
    }

    #[test]
    fn text_output_redacts_quoted_values_and_span_fields() {
        let logs = capture("", || {
            let _s = tracing::info_span!("req", auth = "Authorization: Basic dXNlcg").entered();
            tracing::warn!(cmd = r#"export TOKEN="a b c""#, "run");
        });

        for secret in ["dXNlcg", "a b c", "b c"] {
            assert!(!logs.contains(secret), "{secret:?} leaked: {logs}");
        }
        assert!(logs.contains("WARN"), "{logs}");
    }

    #[test]
    fn values_cannot_forge_extra_text_lines() {
        let logs = capture("", || {
            tracing::warn!(item_id = "x\nERROR forged line", "stage failed");
        });

        assert_eq!(logs.lines().count(), 1, "{logs}");
    }

    // --- cases raised by the ECC re-reviews of PR #6 ---

    #[test]
    fn redacts_values_of_fields_with_secret_names() {
        for toml in ["", "[logging]\nformat = \"json\"\n"] {
            let logs = capture(toml, || {
                let span = tracing::info_span!("s", api_key = tracing::field::Empty);
                let _s = span.enter();
                span.record("api_key", "recordedsecret16");
                tracing::warn!(password = "namedfield14", token = "namedfield15", "login");
                tracing::warn!(pin = 4321u64, password = 9876u64, "numeric");
            });

            for secret in ["namedfield14", "namedfield15", "recordedsecret16", "9876"] {
                assert!(!logs.contains(secret), "{secret:?} leaked: {logs}");
            }
            assert!(logs.contains("login"), "{logs}");
        }
    }

    #[test]
    fn quantity_named_fields_with_text_values_are_redacted() {
        let logs = capture("", || {
            tracing::warn!(refresh_tokens = "rt-secret", max_tokens = 4096u64, "oauth");
        });

        assert!(!logs.contains("rt-secret"), "{logs}");
        assert!(logs.contains("4096"), "{logs}");
    }

    #[test]
    fn token_counts_are_not_redacted() {
        let logs = capture("", || {
            tracing::info!(max_tokens = 4096u64, input_tokens = 5u64, "usage tokens=12");
        });

        for kept in ["4096", "tokens=12"] {
            assert!(logs.contains(kept), "{kept:?} missing: {logs}");
        }
        assert!(!logs.contains("REDACTED"), "{logs}");
    }

    #[test]
    fn json_keeps_numbers_and_booleans_typed() {
        let logs = capture("[logging]\nformat = \"json\"\n", || {
            tracing::info!(n = 5u64, neg = -3i64, ratio = 1.5f64, ok = true, "typed");
        });

        let line = &json_lines(&logs)[0]["fields"];
        assert_eq!(line["n"], 5);
        assert_eq!(line["neg"], -3);
        assert_eq!(line["ratio"], 1.5);
        assert_eq!(line["ok"], true);
    }

    #[test]
    fn json_span_fields_cannot_collide_with_span_name() {
        let logs = capture("[logging]\nformat = \"json\"\n", || {
            let _s = tracing::info_span!("sp", name = "x").entered();
            tracing::info!("inside");
        });

        let span = &json_lines(&logs)[0]["spans"][0];
        assert_eq!(span["name"], "sp");
        assert_eq!(span["fields"]["name"], "x");
    }

    #[test]
    fn panic_hook_logs_the_location_but_never_the_message() {
        let logs = capture("", || {
            let previous = std::panic::take_hook();
            install_panic_hook();
            let result = std::panic::catch_unwind(|| {
                panic!("PANIC-MARKER API_TOKEN=leaked");
            });
            std::panic::set_hook(previous);
            assert!(result.is_err());
        });

        assert!(logs.contains("panicked"), "{logs}");
        assert!(logs.contains("mod.rs"), "location missing: {logs}");
        assert!(!logs.contains("PANIC-MARKER"), "{logs}");
        assert!(!logs.contains("leaked"), "{logs}");
    }

    #[test]
    fn invalid_pattern_is_an_error() {
        let mut config = Config::default();
        config.security.sensitive_patterns = vec!["(".to_string()];

        assert!(matches!(
            subscriber(&config, io::sink),
            Err(LoggingError::InvalidPattern(_))
        ));
    }
}
