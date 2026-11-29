//! Diagnostic logging setup.
//!
//! Every formatted log line passes through the
//! [`SensitiveDetector`](limitmenoi_core::sensitive::SensitiveDetector) before
//! it is written, unless `logging.redact_sensitive = false`. Content bodies
//! are never logged in the first place (see `core.md` → Logging & Error
//! Handling); redaction protects metadata such as commands and paths.

use std::fmt;
use std::io::{self, Write};
use std::sync::Arc;

use limitmenoi_core::config::{Config, LogFormat, LogLevel};
use limitmenoi_core::sensitive::{InvalidPattern, SensitiveDetector};
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::fmt::MakeWriter;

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
        .map_err(|_| LoggingError::AlreadyInitialized)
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
    let writer = RedactingMakeWriter {
        inner: make_writer,
        detector,
    };
    let builder = tracing_subscriber::fmt()
        .with_max_level(level_filter(config.service.log_level))
        .with_ansi(false)
        .with_writer(writer);
    Ok(match config.logging.format {
        LogFormat::Text => Box::new(builder.finish()),
        LogFormat::Json => Box::new(builder.json().finish()),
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

/// Wraps a [`MakeWriter`] so each log line is redacted before it is written.
struct RedactingMakeWriter<W> {
    inner: W,
    detector: Option<Arc<SensitiveDetector>>,
}

impl<'a, W: MakeWriter<'a>> MakeWriter<'a> for RedactingMakeWriter<W> {
    type Writer = RedactingWriter<W::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter {
            inner: self.inner.make_writer(),
            detector: self.detector.clone(),
            buf: Vec::new(),
        }
    }
}

/// Buffers one formatted event, then redacts and forwards it on drop.
///
/// The formatter creates one writer per event and drops it after writing the
/// whole line, so redaction always sees complete lines.
struct RedactingWriter<W: Write> {
    inner: W,
    detector: Option<Arc<SensitiveDetector>>,
    buf: Vec<u8>,
}

impl<W: Write> Write for RedactingWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<W: Write> Drop for RedactingWriter<W> {
    fn drop(&mut self) {
        let result = match &self.detector {
            Some(detector) => {
                let line = String::from_utf8_lossy(&self.buf);
                self.inner.write_all(detector.redact(&line).as_bytes())
            }
            None => self.inner.write_all(&self.buf),
        };
        // A log line that cannot be written must never affect optimization,
        // and there is nowhere left to report it: drop it.
        if result.and_then(|()| self.inner.flush()).is_err() {
            self.buf.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        tracing::subscriber::with_default(sub, f);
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
