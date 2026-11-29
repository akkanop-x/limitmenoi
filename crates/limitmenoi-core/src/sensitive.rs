//! Sensitive-output detection and redaction.
//!
//! See `docs/architecture/security-and-privacy.md` → Sensitive Output
//! Handling. Content returned to the agent is never redacted; this module is
//! for diagnostic logs and, later, analytics exclusion.

use std::borrow::Cow;
use std::fmt;

use regex::Regex;

/// Replacement text for a redacted value.
pub const REDACTED: &str = "[REDACTED]";

/// Built-in detection classes: `(pattern, replacement)`. Applied in order.
const BUILT_IN: [(&str, &str); 5] = [
    // Private-key blocks.
    (
        r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
        "[REDACTED PRIVATE KEY]",
    ),
    // Environment-variable assignments whose names suggest secrets.
    (
        r#"\b([A-Z][A-Z0-9_]*(?:TOKEN|SECRET|PASSWORD|PASSWD|KEY)[A-Z0-9_]*)\s*=\s*(?:"[^"]*"|'[^']*'|\S+)"#,
        "${1}=[REDACTED]",
    ),
    // Lower-case credential assignments, such as `password=...` or `token: ...`.
    (
        r#"(?i)\b(password|passwd|pwd|secret|token|api[_-]?key)(\s*[=:]\s*)(?:"[^"]*"|'[^']*'|[^\s,;&]+)"#,
        "${1}${2}[REDACTED]",
    ),
    // Bearer tokens.
    (r"(?i)\b(bearer)\s+[A-Za-z0-9\-._~+/]+=*", "${1} [REDACTED]"),
    // Passwords embedded in connection strings: scheme://user:password@host
    (
        r"\b([a-zA-Z][a-zA-Z0-9+.\-]*://[^\s:/@]+:)[^\s@/]+@",
        "${1}[REDACTED]@",
    ),
];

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
}

impl SensitiveDetector {
    /// The built-in detection classes plus `extra` user patterns
    /// (`security.sensitive_patterns`), whose whole match is redacted.
    pub fn new(extra: &[String]) -> Result<Self, InvalidPattern> {
        let mut rules = Vec::with_capacity(BUILT_IN.len() + extra.len());
        for (pattern, replacement) in BUILT_IN {
            // Built-in patterns are constants covered by tests.
            let re = Regex::new(pattern).map_err(|e| InvalidPattern {
                index: usize::MAX,
                message: format!("built-in pattern: {e}"),
            })?;
            rules.push((re, replacement.to_string()));
        }
        for (index, pattern) in extra.iter().enumerate() {
            let re = Regex::new(pattern).map_err(|e| InvalidPattern {
                index,
                message: e.to_string(),
            })?;
            rules.push((re, REDACTED.to_string()));
        }
        Ok(Self { rules })
    }

    /// Whether `text` contains anything sensitive.
    pub fn is_sensitive(&self, text: &str) -> bool {
        self.rules.iter().any(|(re, _)| re.is_match(text))
    }

    /// `text` with every sensitive value replaced. Borrows when nothing
    /// matched.
    pub fn redact<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut out = Cow::Borrowed(text);
        for (re, replacement) in &self.rules {
            if let Cow::Owned(replaced) = re.replace_all(&out, replacement.as_str()) {
                out = Cow::Owned(replaced);
            }
        }
        out
    }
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

    #[test]
    fn redaction_is_deterministic() {
        let d = detector();
        let input = "TOKEN=a password=b Bearer c";

        assert_eq!(d.redact(input), d.redact(input));
    }
}
