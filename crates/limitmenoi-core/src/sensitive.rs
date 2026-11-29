//! Sensitive-output detection and redaction.
//!
//! See `docs/architecture/security-and-privacy.md` → Sensitive Output
//! Handling. Content returned to the agent is never redacted; this module is
//! for diagnostic logs and, later, analytics exclusion.

use std::borrow::Cow;
use std::fmt;

use regex::{Captures, Regex};

/// Replacement text for a redacted value.
pub const REDACTED: &str = "[REDACTED]";

/// Words that make a name look like it holds a secret. `[_-]key` matches
/// `API_KEY` or `signing-key` but not `MONKEY`; `pwd` is left out because
/// `PWD` is the shell's working directory.
const SECRET_WORDS: &str = "password|passwd|passphrase|secret|token|credential|\
                            api[_-]?key|access[_-]?key|private[_-]?key|auth[_-]?key|[_-]key";

/// Name suffixes that describe quantities, not secrets: `max_tokens`,
/// `token_count`, `input_tokens`. A token-optimization tool must keep these
/// visible in its diagnostics.
const NOT_SECRET_SUFFIX: &str = r"(?i)(?:tokens|count|limit|budget|usage)$";

/// The secret-name pattern; see [`SECRET_WORDS`].
fn secret_name() -> String {
    format!("(?:[a-z0-9_.-]*?(?:{SECRET_WORDS})[a-z0-9_.-]*|key)")
}

/// A value after a separator: a double-quoted string (escape-aware), a
/// single-quoted string, or a bare word. Never crosses a line break.
const VALUE: &str = r#"(?:"(?:[^"\\\r\n]|\\.)*"|'[^'\r\n]*'|[^\s"',;&}]+)"#;

/// Built-in detection classes as `(pattern, replacement)`, applied in order.
/// Patterns run on raw values, before any log escaping.
fn built_in_rules() -> Vec<(String, &'static str)> {
    let name = secret_name();
    vec![
        // Private-key blocks, including a truncated block with no END line.
        (
            r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----(?:.*?-----END [A-Z0-9 ]*PRIVATE KEY-----|.*)"
                .to_string(),
            "[REDACTED PRIVATE KEY]",
        ),
        // Well-known credential prefixes (AWS, GitHub, Slack).
        (
            r"\b(?:AKIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|xox[abposr]-[A-Za-z0-9-]{10,})\b"
                .to_string(),
            REDACTED,
        ),
        // Authorization headers, with or without a scheme.
        (
            r#"(?i)\b(authorization[ \t]*[:=][ \t]*(?:(?:bearer|basic|digest|token)[ \t]+)?)[^\s"',;]+"#
                .to_string(),
            "${1}[REDACTED]",
        ),
        // Bearer tokens anywhere.
        (
            r"(?i)\b(bearer)[ \t]+[A-Za-z0-9\-._~+/]+=*".to_string(),
            "${1} [REDACTED]",
        ),
        // Passwords in URLs: scheme://user:password@host (password may contain `@`).
        (
            r"\b([a-zA-Z][a-zA-Z0-9+.\-]*://[^\s:/@]+:)[^\s/]*@".to_string(),
            "${1}[REDACTED]@",
        ),
        // Rules below capture the secret name as `n`, so names ending in a
        // quantity suffix (NOT_SECRET_SUFFIX) can be skipped.
        // Assignments: NAME=value (shell, env, query strings, flags).
        (
            format!(r"(?i)\b(?P<n>{name})(?P<sep>[ \t]*=[ \t]*){VALUE}"),
            "${n}${sep}[REDACTED]",
        ),
        // Quoted keys: "name": value (JSON).
        (
            format!(r#"(?i)"(?P<n>{name})(?P<sep>"[ \t]*:[ \t]*){VALUE}"#),
            "\"${n}${sep}[REDACTED]",
        ),
        // name: "quoted value" anywhere, e.g. derived Debug output
        // `Cfg { password: "x" }`. Quoted values only, so prose such as
        // "unexpected token: foo" is left alone.
        (
            format!(r#"(?i)\b(?P<n>{name})(?P<sep>[ \t]*:[ \t]*)"(?:[^"\\\r\n]|\\.)*""#),
            "${n}${sep}[REDACTED]",
        ),
        // Keys at the start of a line: name: value (YAML, headers).
        (
            format!(r"(?im)^(?P<pre>[ \t]*)(?P<n>{name})(?P<sep>[ \t]*:[ \t]*){VALUE}"),
            "${pre}${n}${sep}[REDACTED]",
        ),
        // Space-separated flags: --password value / --token "two words"
        (
            format!(
                r#"(?i)(?P<pre>(?:^|[ \t])--?)(?P<n>{name})(?P<sep>[ \t]+)(?:"(?:[^"\\\r\n]|\\.)*"|'[^'\r\n]*'|[^\s-]\S*)"#
            ),
            "${pre}${n}${sep}[REDACTED]",
        ),
    ]
}

/// A user pattern that failed to compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidPattern {
    /// Index in `security.sensitive_patterns`.
    pub index: usize,
    /// Compiler message.
    pub message: String,
}

impl fmt::Display for InvalidPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "security.sensitive_patterns[{}]: {}",
            self.index, self.message
        )
    }
}

impl std::error::Error for InvalidPattern {}

/// Detects and redacts sensitive values. Uses the `regex` crate, whose
/// matching time is linear in the input, so user patterns cannot cause
/// catastrophic backtracking.
#[derive(Debug, Clone)]
pub struct SensitiveDetector {
    rules: Vec<(Regex, String)>,
    secret_name: Regex,
    not_secret: Regex,
}

impl SensitiveDetector {
    /// The built-in detection classes plus `extra` user patterns
    /// (`security.sensitive_patterns`), whose whole match is redacted.
    ///
    /// A user pattern that matches the empty string is rejected: it would
    /// insert a marker between every character of every log line.
    pub fn new(extra: &[String]) -> Result<Self, InvalidPattern> {
        let built_in = built_in_rules();
        let mut rules = Vec::with_capacity(built_in.len() + extra.len());
        for (pattern, replacement) in built_in {
            // Built-in patterns are fixed and covered by tests; `index` is
            // meaningless for them.
            let re = Regex::new(&pattern).map_err(|e| InvalidPattern {
                index: usize::MAX,
                message: format!("built-in pattern: {e}"),
            })?;
            rules.push((re, replacement.to_string()));
        }
        for (index, pattern) in extra.iter().enumerate() {
            let re = compile_user_pattern(pattern)
                .map_err(|message| InvalidPattern { index, message })?;
            rules.push((re, REDACTED.to_string()));
        }
        let fixed = |pattern: String| {
            Regex::new(&pattern).map_err(|e| InvalidPattern {
                index: usize::MAX,
                message: format!("built-in pattern: {e}"),
            })
        };
        Ok(Self {
            rules,
            secret_name: fixed(format!("(?i)^{}$", secret_name()))?,
            not_secret: fixed(NOT_SECRET_SUFFIX.to_string())?,
        })
    }

    /// Whether `text` contains anything sensitive.
    pub fn is_sensitive(&self, text: &str) -> bool {
        matches!(self.redact(text), Cow::Owned(_))
    }

    /// Whether a field or variable called `name` holds a secret, such as
    /// `password` or `api_key` (but not `max_tokens`).
    pub fn is_secret_name(&self, name: &str) -> bool {
        self.secret_name.is_match(name) && !self.not_secret.is_match(name)
    }

    /// Whether a field `name` with this `value` must be redacted. Like
    /// [`is_secret_name`](Self::is_secret_name), except that a quantity
    /// name (`max_tokens`) is exempt only while its value is a number, so
    /// `refresh_tokens = "abc"` is still redacted.
    pub fn is_secret_field(&self, name: &str, value: &str) -> bool {
        self.secret_name.is_match(name) && !self.is_quantity(name, value)
    }

    /// A quantity-named field holding a plain number: not a secret.
    fn is_quantity(&self, name: &str, value: &str) -> bool {
        let digits = value.trim().trim_matches(|c| c == '"' || c == '\'');
        self.not_secret.is_match(name)
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
    }

    /// `text` with every sensitive value replaced. Borrows when nothing
    /// matched.
    pub fn redact<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut out = Cow::Borrowed(text);
        for (re, replacement) in &self.rules {
            let replaced = re.replace_all(&out, |caps: &Captures<'_>| {
                self.replacement(caps, replacement)
            });
            if let Cow::Owned(replaced) = replaced {
                if replaced != *out {
                    out = Cow::Owned(replaced);
                }
            }
        }
        out
    }

    /// The text for one match: unchanged when the captured name is a
    /// quantity holding a number (`max_tokens=4096`), otherwise the rule's
    /// replacement. The value is everything after the `sep` group.
    fn replacement(&self, caps: &Captures<'_>, template: &str) -> String {
        let quantity = match (caps.name("n"), caps.name("sep"), caps.get(0)) {
            (Some(n), Some(sep), Some(all)) => {
                let value = &all.as_str()[sep.end() - all.start()..];
                self.is_quantity(n.as_str(), value)
            }
            _ => false,
        };
        if quantity {
            return caps[0].to_string();
        }
        let mut out = String::new();
        caps.expand(template, &mut out);
        out
    }
}

/// Compiles a `security.sensitive_patterns` entry, rejecting patterns that
/// match the empty string.
pub fn compile_user_pattern(pattern: &str) -> Result<Regex, String> {
    let re = Regex::new(pattern).map_err(|e| e.to_string())?;
    if re.is_match("") {
        return Err("pattern matches the empty string".to_string());
    }
    Ok(re)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detector() -> SensitiveDetector {
        SensitiveDetector::new(&[]).unwrap()
    }

    fn assert_redacted(input: &str, secret: &str) {
        let d = detector();
        let out = d.redact(input);
        assert!(!out.contains(secret), "{secret:?} survived in {out:?}");
        assert!(out.contains("[REDACTED"), "no marker in {out:?}");
        assert!(d.is_sensitive(input), "{input:?} not flagged");
    }

    #[test]
    fn redacts_secret_env_assignments_but_keeps_the_name() {
        assert_redacted("export GITHUB_TOKEN=ghp_testvalue123", "ghp_testvalue123");
        assert_redacted("DB_PASSWORD='hunter2 x'", "hunter2");
        assert_redacted("AWS_SECRET_ACCESS_KEY=abc/def+ghi", "abc/def+ghi");
        assert_eq!(detector().redact("API_KEY=xyz"), "API_KEY=[REDACTED]");
    }

    #[test]
    fn redacts_lower_case_credential_assignments() {
        assert_redacted("login --password=hunter2", "hunter2");
        assert_redacted("token: abc123def", "abc123def");
        assert_redacted("https://h/?api_key=k3y&x=1", "k3y");
    }

    #[test]
    fn redacts_private_key_blocks() {
        let key =
            "-----BEGIN RSA PRIVATE KEY-----\nMIIEfakefakefake\n-----END RSA PRIVATE KEY-----";
        let input = format!("before\n{key}\nafter");
        assert_redacted(&input, "MIIEfakefakefake");
        let out = detector().redact(&input);
        assert!(
            out.starts_with("before\n") && out.ends_with("\nafter"),
            "{out}"
        );
    }

    #[test]
    fn redacts_bearer_tokens() {
        assert_redacted("Authorization: Bearer eyJhbGciOi.payload.sig", "eyJhbGciOi");
    }

    #[test]
    fn redacts_connection_string_passwords() {
        assert_redacted("postgres://app:s3cr3t@localhost:5432/db", "s3cr3t");
        assert_eq!(
            detector().redact("postgres://app:s3cr3t@localhost/db"),
            "postgres://app:[REDACTED]@localhost/db"
        );
    }

    #[test]
    fn user_patterns_redact_the_whole_match() {
        let d = SensitiveDetector::new(&["INTERNAL-[0-9]+".to_string()]).unwrap();

        assert_eq!(
            d.redact("ticket INTERNAL-42 open"),
            "ticket [REDACTED] open"
        );
        assert!(d.is_sensitive("INTERNAL-7"));
    }

    #[test]
    fn invalid_user_pattern_reports_its_index() {
        let err = SensitiveDetector::new(&["ok".to_string(), "(".to_string()]).unwrap_err();

        assert_eq!(err.index, 1);
    }

    #[test]
    fn ordinary_output_is_untouched_and_borrowed() {
        let d = detector();
        for text in [
            "error[E0308]: mismatched types\n --> src/main.rs:2:5",
            "test tests::keyboard_layout ... ok",
            "running 3 tests",
            "https://example.com/docs",
        ] {
            assert!(
                matches!(d.redact(text), Cow::Borrowed(_)),
                "{text:?} changed"
            );
            assert!(!d.is_sensitive(text), "{text:?} flagged");
        }
    }

    // --- cases raised by the ECC rust and security reviews of PR #6 ---

    #[test]
    fn redacts_prefixed_and_suffixed_secret_names() {
        for (input, secret) in [
            ("access_token=abc123", "abc123"),
            ("client_secret=cs99", "cs99"),
            ("db_password=dbpw1", "dbpw1"),
            ("my_API_KEY=k9", "k9"),
            ("githubToken=gt7", "gt7"),
            ("auth_token: at5", "at5"),
            ("export GITHUB_TOKEN=ghx", "ghx"),
        ] {
            assert_redacted(input, secret);
        }
    }

    #[test]
    fn redacts_quoted_values_including_spaces_and_escaped_quotes() {
        assert_redacted(r#"export TOKEN="quoted secret2" x"#, "secret2");
        assert_redacted(r#"X_PASSWORD="abc\"def" next"#, "def");
        let out = detector().redact(r#"X_PASSWORD="abc\"def" next"#);
        assert!(out.ends_with(" next"), "{out}");
    }

    #[test]
    fn redacts_json_and_yaml_keys() {
        assert_redacted(r#"curl -d '{"password":"jsonsecret1"}'"#, "jsonsecret1");
        assert_redacted(r#"{"api_key": "k-123"}"#, "k-123");
        assert_redacted("config:\n  AWS_SECRET_ACCESS_KEY: yamlsecret", "yamlsecret");
    }

    #[test]
    fn redacts_space_separated_cli_secrets() {
        assert_redacted("login --password hunter2 --user bob", "hunter2");
    }

    #[test]
    fn redacts_authorization_headers() {
        assert_redacted("Authorization: Basic dXNlcjpwYXNz", "dXNlcjpwYXNz");
        assert_redacted("Authorization: Token tok999", "tok999");
        assert_redacted("token: Bearer abc", "abc");
    }

    #[test]
    fn redacts_well_known_token_prefixes() {
        for secret in [
            "AKIAABCDEFGHIJKLMNOP",
            "ghp_abcdefghijklmnopqrstuvwxyz0123",
            "github_pat_abcdefghijklmnopqrstuv_0123",
            "xoxb-1234567890-abcdefghij",
        ] {
            assert_redacted(&format!("value {secret} end"), secret);
        }
    }

    #[test]
    fn redacts_unterminated_private_key() {
        assert_redacted(
            "-----BEGIN RSA PRIVATE KEY-----\nAAAsecretpart\n(truncated)",
            "AAAsecretpart",
        );
    }

    #[test]
    fn redacts_url_password_containing_at_sign() {
        assert_redacted("postgres://user:p@ss@host/db", "ss@host");
        assert_eq!(
            detector().redact("postgres://user:p@ss@host/db"),
            "postgres://user:[REDACTED]@host/db"
        );
    }

    #[test]
    fn does_not_redact_lookalikes() {
        let d = detector();
        for text in [
            "MONKEY=banana",
            "PWD=/home/user/project",
            "unexpected token: foo at line 3",
            "keyboard=us",
            "basic tests passed",
            "the token was invalid",
        ] {
            assert_eq!(d.redact(text), text, "{text:?} changed");
        }
    }

    #[test]
    fn value_does_not_continue_onto_the_next_line() {
        let out = detector().redact("API_KEY=\nnext line");

        assert_eq!(out, "API_KEY=\nnext line");
    }

    // --- cases raised by the ECC security re-review of PR #6 ---

    #[test]
    fn recognizes_secret_field_names() {
        let d = detector();
        for name in [
            "password",
            "token",
            "API_KEY",
            "access_token",
            "client_secret",
            "key",
        ] {
            assert!(d.is_secret_name(name), "{name:?}");
        }
        for name in [
            "item_id",
            "session_id",
            "stage",
            "monkey",
            "keyboard",
            "message",
        ] {
            assert!(!d.is_secret_name(name), "{name:?}");
        }
    }

    #[test]
    fn redacts_debug_formatted_struct_fields() {
        assert_redacted(
            r#"Cfg { user: "bob", password: "dbgsecret8" }"#,
            "dbgsecret8",
        );
        let out = detector().redact(r#"Cfg { user: "bob", password: "dbgsecret8" }"#);
        assert!(out.contains(r#"user: "bob""#), "{out}");
    }

    #[test]
    fn token_counts_are_not_secrets() {
        let d = detector();
        for text in [
            "max_tokens=4096",
            "tokens=12",
            "input_tokens: 5",
            "token_count=5",
            "--max-tokens 100",
        ] {
            assert_eq!(d.redact(text), text, "{text:?} changed");
            assert!(!d.is_sensitive(text), "{text:?} flagged");
        }
        for name in ["max_tokens", "tokens", "token_count", "output_tokens"] {
            assert!(!d.is_secret_name(name), "{name:?}");
        }
    }

    #[test]
    fn quantity_names_with_non_numeric_values_are_still_secrets() {
        for (input, secret) in [
            ("refresh_tokens=abc", "abc"),
            ("SECRET_TOKENS=s3", "s3"),
            ("api_token_count=hunter2", "hunter2"),
            ("token_limit=tl9", "tl9"),
            ("Cfg { access_tokens: \"at1\" }", "at1"),
        ] {
            assert_redacted(input, secret);
        }
        let d = detector();
        assert!(d.is_secret_field("refresh_tokens", "abc"));
        assert!(!d.is_secret_field("refresh_tokens", "12"));
        assert!(!d.is_secret_field("max_tokens", "\"4096\""));
        assert!(
            d.is_secret_field("password", "1234"),
            "numeric passwords stay secret"
        );
    }

    #[test]
    fn redacts_quoted_space_separated_flag_value() {
        assert_redacted(r#"run --token "two words" --x"#, "words");
    }

    #[test]
    fn rejects_user_pattern_matching_the_empty_string() {
        for pattern in ["", "a*", "(x)?"] {
            let err = SensitiveDetector::new(&[pattern.to_string()]).unwrap_err();
            assert_eq!(err.index, 0, "{pattern:?}");
        }
    }

    #[test]
    fn redaction_is_deterministic() {
        let d = detector();
        let input = "TOKEN=a password=b Bearer c";

        assert_eq!(d.redact(input), d.redact(input));
    }
}
