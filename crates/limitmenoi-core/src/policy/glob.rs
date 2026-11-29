//! Exclusion globs, translated to regexes (no glob dependency).
//!
//! Matching errs toward excluding more: a missed exclusion would modify
//! content the user asked to leave alone, while an extra one only loses some
//! reduction (design: `docs/superpowers/specs/2026-11-30-rules-and-policy-design.md`).

use regex::Regex;

/// A `[policy.exclusions].paths` glob.
///
/// `**` matches any characters including `/`; `*` and `?` stop at `/`. The
/// pattern may match the whole path or any suffix starting after a `/`
/// (gitignore-like), so `secrets/**` matches `/home/u/proj/secrets/key`.
/// `\` in paths is treated as `/`, and ASCII case is ignored.
#[derive(Debug, Clone)]
pub struct PathGlob(Regex);

impl PathGlob {
    /// Compiles `pattern`, or returns why it cannot be compiled.
    pub fn new(pattern: &str) -> Result<PathGlob, String> {
        let body = translate(pattern, "[^/]*", "[^/]", true);
        Regex::new(&format!("(?i)^(?:.*/)?{body}$"))
            .map(Self)
            .map_err(|e| e.to_string())
    }

    /// Whether `path` matches.
    pub fn is_match(&self, path: &str) -> bool {
        self.0.is_match(&path.replace('\\', "/"))
    }
}

/// A `[policy.exclusions].commands` glob, matched against the whole command
/// string (trimmed). `*` matches any characters and `?` one character.
/// Case-sensitive.
#[derive(Debug, Clone)]
pub struct CommandGlob(Regex);

impl CommandGlob {
    /// Compiles `pattern`, or returns why it cannot be compiled.
    pub fn new(pattern: &str) -> Result<CommandGlob, String> {
        let body = translate(pattern, ".*", ".", false);
        Regex::new(&format!("^{body}$"))
            .map(Self)
            .map_err(|e| e.to_string())
    }

    /// Whether `command` matches.
    pub fn is_match(&self, command: &str) -> bool {
        self.0.is_match(command.trim())
    }
}

/// The regex body for a glob: `star` for `*`, `one` for `?`, `.*` for `**`
/// when `double_star` is set, every other character escaped.
fn translate(pattern: &str, star: &str, one: &str, double_star: bool) -> String {
    let mut body = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if double_star && chars.peek() == Some(&'*') => {
                chars.next();
                body.push_str(".*");
            }
            '*' => body.push_str(star),
            '?' => body.push_str(one),
            other => body.push_str(&regex::escape(other.encode_utf8(&mut [0; 4]))),
        }
    }
    body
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
    fn command_star_matches_everything() {
        let glob = command("cargo test*");
        assert!(glob.is_match("cargo test"));
        assert!(glob.is_match("  cargo test --manifest-path crates/x/Cargo.toml "));
        assert!(!glob.is_match("cargo build"));
        assert!(!command("Cargo test*").is_match("cargo test"));
    }
}
