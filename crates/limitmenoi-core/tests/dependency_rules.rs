//! Enforces the crate dependency rules in
//! `docs/architecture/workspace-and-crates.md` by reading each manifest.

use std::fs;
use std::path::PathBuf;

fn crates_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/ directory")
        .to_path_buf()
}

/// Dependency names declared in the `[dependencies]` table of a crate manifest.
fn dependencies(krate: &str) -> Vec<String> {
    let path = crates_dir().join(krate).join("Cargo.toml");
    let manifest = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let mut in_deps = false;
    let mut deps = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
            continue;
        }
        if in_deps && !line.is_empty() && !line.starts_with('#') {
            let name = line.split(['=', '.']).next().unwrap().trim();
            deps.push(name.to_string());
        }
    }
    deps
}

#[test]
fn core_depends_on_no_workspace_crate_and_no_async_runtime() {
    let deps = dependencies("limitmenoi-core");
    let bad: Vec<_> = deps
        .iter()
        .filter(|d| d.starts_with("limitmenoi-") || d.as_str() == "tokio")
        .collect();
    assert!(bad.is_empty(), "limitmenoi-core must not depend on {bad:?}");
}

#[test]
fn engine_depends_only_on_core_among_workspace_crates() {
    let deps = dependencies("limitmenoi-engine");
    let workspace: Vec<_> = deps
        .iter()
        .filter(|d| d.starts_with("limitmenoi-"))
        .collect();
    assert_eq!(workspace, ["limitmenoi-core"]);
}

#[test]
fn only_storage_depends_on_the_database_library() {
    for krate in [
        "limitmenoi-core",
        "limitmenoi-engine",
        "limitmenoi-adapters",
        "limitmenoi-runtime",
        "limitmenoi-cli",
    ] {
        assert!(
            !dependencies(krate).iter().any(|d| d == "rusqlite"),
            "{krate} must not depend on rusqlite"
        );
    }
}
