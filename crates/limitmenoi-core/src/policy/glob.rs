//! Exclusion globs, translated to regexes (no glob dependency).
//!
//! Matching errs toward excluding more: a missed exclusion would modify
//! content the user asked to leave alone, while an extra one only loses some
//! reduction (design: `docs/superpowers/specs/2026-11-30-rules-and-policy-design.md`).

use regex::Regex;

/// A `[policy.exclusions].paths` glob.
///
/// - `**` matches any characters including `/` (`**/` may also match
///   nothing); `*` and `?` stop at `/`. Wildcards match newlines too.
/// - The pattern may match the whole path or any part of it that starts
///   after a `/` (or a drive's `:`), and a match also covers everything
///   below it, so `secrets`, `secrets/` and `secrets/**` all match
///   `/home/u/proj/secrets/key`.
/// - `\` is a separator in both pattern and path; case is ignored (Unicode
///   simple case folding).
/// - A path is checked as given and with `.`, `..` and repeated separators
///   collapsed; either match excludes it. Symlinks are not resolved.
#[derive(Debug, Clone)]
pub struct PathGlob(Regex);

impl PathGlob {
    /// Compiles `pattern`, or returns why it cannot be compiled.
    pub fn new(pattern: &str) -> Result<PathGlob, String> {
        let pattern = pattern.replace('\\', "/");
        let pattern = pattern.trim_matches('/');
        if pattern.is_empty() {
            return Err("the pattern is empty".to_string());
        }
        let body = translate_path(pattern);
        Regex::new(&format!("(?is)^(?:.*[/:])?{body}(?:/.*)?$"))
            .map(Self)
            .map_err(|e| e.to_string())
    }

    /// Whether `path` matches.
    pub fn is_match(&self, path: &str) -> bool {
        let path = path.replace('\\', "/");
        self.0.is_match(&path) || self.0.is_match(&normalize(&path))
    }
}

/// The path with empty and `.` segments removed and `..` applied lexically.
fn normalize(path: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." if segments.last().is_some_and(|last| *last != "..") => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    let joined = segments.join("/");
    if path.starts_with('/') {
        format!("/{joined}")
    } else {
        joined
    }
}

/// The regex body for a path glob.
fn translate_path(pattern: &str) -> String {
    let mut body = String::new();
    let mut rest = pattern;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("**/") {
            body.push_str("(?:.*/)?");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("**") {
            body.push_str(".*");
            rest = after;
        } else {
            match c {
                '*' => body.push_str("[^/]*"),
                '?' => body.push_str("[^/]"),
                other => body.push_str(&regex::escape(other.encode_utf8(&mut [0; 4]))),
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    body
}

/// A `[policy.exclusions].commands` glob, matched against the whole command
/// string (trimmed). `*` matches any characters, newlines included, and `?`
/// one character. Case-sensitive.
#[derive(Debug, Clone)]
pub struct CommandGlob(Regex);

impl CommandGlob {
    /// Compiles `pattern`, or returns why it cannot be compiled.
    pub fn new(pattern: &str) -> Result<CommandGlob, String> {
        let body: String = pattern
            .chars()
            .map(|c| match c {
                '*' => ".*".to_string(),
                '?' => ".".to_string(),
                other => regex::escape(other.encode_utf8(&mut [0; 4])),
            })
            .collect();
        Regex::new(&format!("(?s)^{body}$"))
            .map(Self)
            .map_err(|e| e.to_string())
    }

    /// Whether `command` matches.
    pub fn is_match(&self, command: &str) -> bool {
        self.0.is_match(command.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(pattern: &str) -> PathGlob {
        PathGlob::new(pattern).unwrap()
    }

    fn command(pattern: &str) -> CommandGlob {
        CommandGlob::new(pattern).unwrap()
    }

    #[test]
    fn double_star_crosses_directories() {
        let glob = path("secrets/**");
        for p in [
            "secrets/key",
            "secrets/a/b",
            "src/secrets/key",
            "/home/u/proj/secrets/key",
        ] {
            assert!(glob.is_match(p), "{p}");
        }
        for p in ["secretsx/key", "mysecrets/key"] {
            assert!(!glob.is_match(p), "{p}");
        }
    }

    #[test]
    fn single_star_stays_in_one_directory() {
        assert!(path("*.lock").is_match("Cargo.lock"));
        assert!(path("*.lock").is_match("a/b/Cargo.lock"));
        assert!(path("src/*.rs").is_match("src/main.rs"));
        assert!(path("src/*.rs").is_match("x/src/main.rs"));
        assert!(!path("src/*.rs").is_match("src/a/main.rs"));
    }

    #[test]
    fn question_mark_is_one_character() {
        let glob = path("file?.txt");
        assert!(glob.is_match("file1.txt"));
        assert!(!glob.is_match("file12.txt"));
        assert!(!glob.is_match("file/.txt"));
    }

    #[test]
    fn other_characters_are_literal() {
        let glob = path("a+b(1).txt");
        assert!(glob.is_match("a+b(1).txt"));
        assert!(!glob.is_match("aab1.txt"));
    }

    #[test]
    fn windows_paths_and_case_are_matched() {
        assert!(path("secrets/**").is_match(r"C:\Proj\Secrets\key.pem"));
    }

    #[test]
    fn wildcards_match_across_newlines() {
        assert!(command("git commit*").is_match("git commit -m \"a\nb\""));
        assert!(command("*").is_match("a\nb"));
        assert!(path("secrets/**").is_match("secrets/key\n.pem"));
        assert!(path("secrets/**").is_match("a\nb/secrets/key"));
    }

    #[test]
    fn backslashes_in_patterns_are_separators() {
        let glob = path(r"src\secrets\**");
        assert!(glob.is_match("src/secrets/k"));
        assert!(glob.is_match(r"src\secrets\k"));
        assert!(path(r"C:\proj\secrets\**").is_match(r"C:\proj\secrets\k"));
    }

    #[test]
    fn directory_patterns_cover_their_contents() {
        for pattern in ["secrets", "secrets/", "/secrets/**", "secrets/**"] {
            let glob = path(pattern);
            assert!(glob.is_match("secrets/key"), "{pattern}");
            assert!(glob.is_match("/home/u/secrets/key"), "{pattern}");
        }
        assert!(path("**/x.rs").is_match("x.rs"));
        assert!(path("src/**/x.rs").is_match("src/x.rs"));
        assert!(path("src/**/x.rs").is_match("src/a/b/x.rs"));
    }

    #[test]
    fn dot_segments_and_repeated_separators_cannot_hide_a_path() {
        assert!(path("config/secrets/**").is_match("config/public/../secrets/k"));
        assert!(path("secrets/*").is_match("secrets//key"));
        assert!(path("secrets/*").is_match("secrets/./key"));
        assert!(path("secrets/**").is_match(r"C:secrets\key"));
    }

    #[test]
    fn empty_path_patterns_are_rejected() {
        for pattern in ["", "/", "//", r"\"] {
            assert!(PathGlob::new(pattern).is_err(), "{pattern:?}");
        }
    }

    #[test]
    fn command_star_matches_everything() {
        let glob = command("cargo test*");
        assert!(glob.is_match("cargo test"));
        assert!(glob.is_match("  cargo test --manifest-path crates/x/Cargo.toml "));
        assert!(!glob.is_match("cargo build"));
        assert!(!command("Cargo test*").is_match("cargo test"));
    }
}
