use super::*;
use crate::config::Config;
use crate::model::{ContentItem, ContentKind, ItemId, ItemSource, PolicyLevel, SessionId};
use crate::rules::default_rules;

fn resolver(toml: &str) -> PolicyResolver {
    PolicyResolver::new(&Config::from_toml("test.toml", toml).unwrap()).unwrap()
}

fn item(session: &str, kind: ContentKind, body: &str) -> ContentItem {
    ContentItem {
        id: ItemId::new("i1"),
        session_id: SessionId::new(session),
        kind,
        body: body.to_string(),
        source: ItemSource::default(),
    }
}

fn with_source(mut item: ContentItem, command: Option<&str>, path: Option<&str>) -> ContentItem {
    item.source = ItemSource {
        command: command.map(str::to_string),
        path: path.map(str::to_string),
    };
    item
}

#[test]
fn level_comes_from_the_adapter_override_then_the_global_level() {
    let r = resolver("[policy]\nlevel = \"safe\"\n[adapters.codex]\npolicy_level = \"advanced\"\n");
    let level = |session| r.resolve(&item(session, ContentKind::BuildLog, "x")).level;

    assert_eq!(level("codex:1"), PolicyLevel::Advanced);
    assert_eq!(level("claude_code:1"), PolicyLevel::Safe);
    assert_eq!(level("codex"), PolicyLevel::Safe);
}

#[test]
fn rules_follow_the_resolved_level() {
    let r = resolver("[adapters.codex]\npolicy_level = \"advanced\"\n");

    let policy = r.resolve(&item("codex:1", ContentKind::BuildLog, "x"));

    assert_eq!(policy.rules, default_rules(PolicyLevel::Advanced));
    assert!(policy.is_enabled(crate::rules::RuleId::LimitOutputLength));
}

#[test]
fn content_kind_exclusion() {
    let r = resolver("[policy.exclusions]\ncontent_kinds = [\"build_log\"]\n");

    let excluded = r.resolve(&item("a:1", ContentKind::BuildLog, "x")).excluded;
    let kept = r
        .resolve(&item("a:1", ContentKind::TestResult, "x"))
        .excluded;

    assert_eq!(excluded, Some(Exclusion::ContentKind));
    assert_eq!(kept, None);
}

#[test]
fn path_and_command_exclusions_apply_only_when_known() {
    let r =
        resolver("[policy.exclusions]\npaths = [\"secrets/**\"]\ncommands = [\"make secret*\"]\n");
    let base = item("a:1", ContentKind::TerminalOutput, "x");

    let by_path = with_source(base.clone(), None, Some("/p/secrets/k"));
    let by_command = with_source(base.clone(), Some("make secrets"), None);

    assert_eq!(r.resolve(&by_path).excluded, Some(Exclusion::Path));
    assert_eq!(r.resolve(&by_command).excluded, Some(Exclusion::Command));
    assert_eq!(r.resolve(&base).excluded, None);
}

#[test]
fn exclusion_wins_over_protection_and_level() {
    let r = resolver(
        "[policy]\nlevel = \"advanced\"\n[policy.exclusions]\ncontent_kinds = [\"build_log\"]\n",
    );

    let policy = r.resolve(&item("a:1", ContentKind::BuildLog, "error: boom"));

    assert_eq!(policy.level, PolicyLevel::Advanced);
    assert_eq!(policy.excluded, Some(Exclusion::ContentKind));
}

#[test]
fn protected_lines_include_user_patterns() {
    let r = resolver("[policy.exclusions]\nprotected_patterns = [\"ACME-\\\\d+\"]\n");

    let policy = r.resolve(&item(
        "a:1",
        ContentKind::TerminalOutput,
        "ACME-7 happened\nnoise",
    ));

    assert_eq!(policy.protected.lines(), ["ACME-7 happened"]);
}

#[test]
fn resolution_is_deterministic() {
    let r = resolver("[policy]\nlevel = \"balanced\"\n");
    let it = item("a:1", ContentKind::TestResult, "test x ... FAILED\nok");

    assert_eq!(r.resolve(&it), r.resolve(&it));
}

#[test]
fn a_fixed_resolver_uses_the_level_defaults_only() {
    let r = PolicyResolver::fixed(PolicyLevel::Balanced);

    let policy = r.resolve(&item("a:1", ContentKind::BuildLog, "error: boom"));

    assert_eq!(policy.level, PolicyLevel::Balanced);
    assert_eq!(policy.rules, default_rules(PolicyLevel::Balanced));
    assert_eq!(policy.excluded, None);
    assert_eq!(policy.protected.lines(), ["error: boom"]);
}

#[test]
fn excluded_items_skip_protection_work() {
    let r = resolver("[policy.exclusions]\ncontent_kinds = [\"build_log\"]\n");

    let policy = r.resolve(&item("a:1", ContentKind::BuildLog, "error: boom"));

    assert!(policy.protected.is_empty());
}

#[test]
fn an_unavailable_policy_excludes_every_item() {
    let r = PolicyResolver::unavailable(PolicyLevel::Advanced);

    let policy = r.resolve(&item("a:1", ContentKind::TerminalOutput, "x"));

    assert_eq!(policy.excluded, Some(Exclusion::PolicyUnavailable));
}
