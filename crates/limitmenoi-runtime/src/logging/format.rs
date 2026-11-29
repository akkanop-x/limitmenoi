//! Text and JSON formatters that redact every field value *before* escaping.
//!
//! Redacting raw values (not formatted lines) means escaping cannot change
//! the shape of a secret, and redaction cannot break the output syntax.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use limitmenoi_core::sensitive::SensitiveDetector;
use tracing::field::{Field, Visit};
use tracing::span::Record;
use tracing::{Event, Subscriber};
use tracing_subscriber::field::RecordFields;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime, SystemTime};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields, FormattedFields};
use tracing_subscriber::registry::LookupSpan;

/// Applies the detector to raw field values; `None` disables redaction.
#[derive(Clone)]
pub(super) struct Redactor(pub(super) Option<Arc<SensitiveDetector>>);

impl Redactor {
    fn apply(&self, value: String) -> String {
        match &self.0 {
            Some(detector) => match detector.redact(&value) {
                Cow::Borrowed(_) => value,
                Cow::Owned(redacted) => redacted,
            },
            None => value,
        }
    }

    /// Collects `fields` as `(name, redacted value)` pairs.
    fn collect(&self, fields: &impl RecordFields) -> Vec<(&'static str, String)> {
        let mut collector = Collector {
            redactor: self,
            fields: Vec::new(),
        };
        fields.record(&mut collector);
        collector.fields
    }
}

struct Collector<'r> {
    redactor: &'r Redactor,
    fields: Vec<(&'static str, String)>,
}

impl Visit for Collector<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        let value = self.redactor.apply(value.to_string());
        self.fields.push((field.name(), value));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        let value = self.redactor.apply(format!("{value:?}"));
        self.fields.push((field.name(), value));
    }
}

// --- text ------------------------------------------------------------------

/// Span fields for text output: `name="value" name="value"`.
pub(super) struct TextFields(pub(super) Redactor);

impl<'w> FormatFields<'w> for TextFields {
    fn format_fields<R: RecordFields>(&self, mut writer: Writer<'w>, fields: R) -> fmt::Result {
        write_text_pairs(&mut writer, &self.0.collect(&fields))
    }
}

/// Writes `name="value"` pairs; values are Debug-quoted, so quotes and line
/// breaks are escaped and cannot forge extra log lines.
fn write_text_pairs(writer: &mut Writer<'_>, fields: &[(&'static str, String)]) -> fmt::Result {
    for (i, (name, value)) in fields.iter().enumerate() {
        if i > 0 {
            writer.write_char(' ')?;
        }
        write!(writer, "{name}={value:?}")?;
    }
    Ok(())
}

/// `TIMESTAMP LEVEL span{fields}: target: message name="value" ...`
pub(super) struct TextFormat(pub(super) Redactor);

impl<S, N> FormatEvent<S, N> for TextFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'w> FormatFields<'w> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let meta = event.metadata();
        SystemTime.format_time(&mut writer)?;
        write!(writer, " {:>5} ", meta.level())?;
        if let Some(scope) = ctx.event_scope() {
            for span in scope.from_root() {
                writer.write_str(span.name())?;
                let ext = span.extensions();
                if let Some(f) = ext.get::<FormattedFields<N>>().filter(|f| !f.is_empty()) {
                    write!(writer, "{{{}}}", f.fields)?;
                }
                writer.write_str(": ")?;
            }
        }
        write!(writer, "{}: ", meta.target())?;
        let mut fields = self.0.collect(event);
        if let Some(i) = fields.iter().position(|(name, _)| *name == "message") {
            let (_, message) = fields.remove(i);
            write!(writer, "{}", message.escape_debug())?;
            if !fields.is_empty() {
                writer.write_char(' ')?;
            }
        }
        write_text_pairs(&mut writer, &fields)?;
        writeln!(writer)
    }
}

// --- JSON ------------------------------------------------------------------

/// Span fields for JSON output: `"name":"value","name":"value"` (object
/// members, embedded by [`JsonFormat`]).
pub(super) struct JsonFields(pub(super) Redactor);

impl<'w> FormatFields<'w> for JsonFields {
    fn format_fields<R: RecordFields>(&self, mut writer: Writer<'w>, fields: R) -> fmt::Result {
        write_json_members(&mut writer, &self.0.collect(&fields))
    }

    fn add_fields(
        &self,
        current: &'w mut FormattedFields<Self>,
        fields: &Record<'_>,
    ) -> fmt::Result {
        if !current.fields.is_empty() {
            current.fields.push(',');
        }
        self.format_fields(current.as_writer(), fields)
    }
}

fn write_json_members(writer: &mut Writer<'_>, fields: &[(&'static str, String)]) -> fmt::Result {
    for (i, (name, value)) in fields.iter().enumerate() {
        if i > 0 {
            writer.write_char(',')?;
        }
        write_json_str(writer, name)?;
        writer.write_char(':')?;
        write_json_str(writer, value)?;
    }
    Ok(())
}

/// Writes `s` as a JSON string literal.
fn write_json_str(writer: &mut Writer<'_>, s: &str) -> fmt::Result {
    writer.write_char('"')?;
    for c in s.chars() {
        match c {
            '"' => writer.write_str("\\\"")?,
            '\\' => writer.write_str("\\\\")?,
            '\n' => writer.write_str("\\n")?,
            '\r' => writer.write_str("\\r")?,
            '\t' => writer.write_str("\\t")?,
            c if c.is_control() => write!(writer, "\\u{:04x}", u32::from(c))?,
            c => writer.write_char(c)?,
        }
    }
    writer.write_char('"')
}

/// One JSON object per line:
/// `{"timestamp":..,"level":..,"target":..,"fields":{..},"spans":[{"name":..,..}]}`
pub(super) struct JsonFormat(pub(super) Redactor);

impl<S, N> FormatEvent<S, N> for JsonFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'w> FormatFields<'w> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let meta = event.metadata();
        // RFC 3339 timestamps contain no characters that need escaping.
        writer.write_str("{\"timestamp\":\"")?;
        SystemTime.format_time(&mut writer)?;
        writer.write_str("\",\"level\":")?;
        write_json_str(&mut writer, meta.level().as_str())?;
        writer.write_str(",\"target\":")?;
        write_json_str(&mut writer, meta.target())?;
        writer.write_str(",\"fields\":{")?;
        write_json_members(&mut writer, &self.0.collect(event))?;
        writer.write_str("},\"spans\":[")?;
        if let Some(scope) = ctx.event_scope() {
            for (i, span) in scope.from_root().enumerate() {
                if i > 0 {
                    writer.write_char(',')?;
                }
                writer.write_str("{\"name\":")?;
                write_json_str(&mut writer, span.name())?;
                let ext = span.extensions();
                if let Some(f) = ext.get::<FormattedFields<N>>().filter(|f| !f.is_empty()) {
                    write!(writer, ",{}", f.fields)?;
                }
                writer.write_char('}')?;
            }
        }
        writer.write_str("]}\n")
    }
}
