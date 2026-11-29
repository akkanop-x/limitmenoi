//! Protection rules: which lines of an item must survive every filtering
//! stage (rule-engine.md: `preserve-errors-and-paths`,
//! `preserve-test-failures`, plus user `protected_patterns`).
//!
//! Protection is line-level (approach A in the Phase 2 rules-and-policy
//! design): a line is protected if any rule matches it, and the pipeline
//! checks after each stage that every distinct protected line is still
//! present, verbatim and in order. Identical copies may merge.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

/// `preserve-errors-and-paths`: severity markers, stack frames, and file
/// paths with a line number. A zero count ("0 errors") has no `error` word
/// boundary match and is not protected.
static ERRORS_AND_PATHS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compile(&[
        // Severity words: error, error[E0308], warning, fatal, panic(ked).
        r"(?i)\b(error|warning|fatal|panic|panicked)\b",
        // Exception or error type names followed by a message.
        r"\b[A-Za-z_][A-Za-z0-9_]*(Error|Exception)\b:",
        // Python traceback header and frames.
        r"^Traceback \(most recent call last\)",
        r#"^\s*File ".+", line \d+"#,
        // JavaScript-style frames: `at fn (file:1:2)` or `at file:1:2`.
        r"^\s+at .+:\d+(:\d+)?\)?\s*$",
        // rustc location arrows.
        r"^\s*--> .+:\d+(:\d+)?",
        // Package-manager and tool failures (counts must be non-zero).
        r"\bERR!",
        r"(?i)\bexception\b",
        r"(?i)\b[1-9][0-9]*\s+(errors|warnings)\b",
        r"(?i)\b(command|build) failed\b",
        r"(?i)\bsegmentation fault\b",
        r"(?i)\bexit (status|code) [1-9][0-9]*",
        // A file path with a line number: `path.ext:12`, `path.ext:12:3`,
        // `path.ext(12,3)`.
        r"[A-Za-z0-9_./\\-]+\.[A-Za-z0-9]+:\d+",
        r"[A-Za-z0-9_./\\-]+\.[A-Za-z0-9]+\(\d+,\d+\)",
    ])
});

/// `preserve-test-failures`: failing tests, assertions, expected/actual
/// values and failure summaries.
static TEST_FAILURES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compile(&[
        // cargo test, pytest and summary lines.
        r"\bFAILED\b",
        // go test: a failing test and a failing package.
        r"^\s*--- FAIL:",
        r"^FAIL\b",
        // Summary counts such as `1 failed` (pytest, Jest).
        r"(?i)\b[1-9][0-9]*\s+failed\b",
        // Jest failure headings.
        r"^\s*●",
        // Assertions.
        r"(?i)\bassert(ion)?\b",
        // cargo test assert_eq! values.
        r"^\s*(left|right):",
        // Jest and similar expected/received values.
        r"^\s*(Expected|Received|expected|actual|Actual):",
        // pytest detail lines.
        r"^E\s{2,}",
    ])
});

/// ANSI escape sequences (CSI, such as colours).
static ANSI: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]").expect("valid ANSI pattern"));

fn compile(patterns: &[&str]) -> Vec<Regex> {
    patterns
        .iter()
        .map(|p| Regex::new(p).expect("built-in protection pattern is valid"))
        .collect()
}

/// The distinct protected lines of an item, in order of first occurrence,
/// each without a trailing `\r`.
///
/// Its `Debug` output shows only how many lines there are, never their
/// text, so it cannot leak content into logs.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct ProtectedLines(Vec<String>);

impl std::fmt::Debug for ProtectedLines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ProtectedLines({} lines)", self.0.len())
    }
}

impl ProtectedLines {
    /// The protected lines.
    pub fn lines(&self) -> &[String] {
        &self.0
    }

    /// Whether nothing is protected.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether every protected line appears in `output` as a whole line,
    /// verbatim (trailing `\r` ignored), in the original order. Extra lines,
    /// such as markers on their own line, are allowed between them.
    pub fn preserved_in(&self, output: &str) -> bool {
        let mut expected = self.0.iter().peekable();
        for line in output.split('\n').map(without_cr) {
            if expected.peek().is_some_and(|next| next.as_str() == line) {
                expected.next();
            }
        }
        expected.peek().is_none()
    }
}

/// The protected lines of `text`: those matched by a built-in protection
/// rule or by one of `user_patterns`. Each pattern is applied to one line at
/// a time.
pub fn protect(text: &str, user_patterns: &[Regex]) -> ProtectedLines {
    let mut seen = HashSet::new();
    let mut lines = Vec::new();
    for line in text.split('\n').map(without_cr) {
        // Colour codes are stripped for matching only; the protected line
        // is the original text.
        let plain = ANSI.replace_all(line, "");
        let protected = ERRORS_AND_PATHS
            .iter()
            .chain(TEST_FAILURES.iter())
            .chain(user_patterns)
            .any(|rule| rule.is_match(&plain));
        if protected && seen.insert(line) {
            lines.push(line.to_string());
        }
    }
    ProtectedLines(lines)
}

fn without_cr(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}

#[cfg(test)]
#[path = "protect_tests.rs"]
mod tests;
