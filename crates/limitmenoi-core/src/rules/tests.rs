use super::*;
use crate::config::RulesConfig;
use crate::model::PolicyLevel;

fn rules(set: &RuleSet) -> Vec<RuleId> {
    set.iter().collect()
}

fn config(enabled: &[&str], disabled: &[&str]) -> RulesConfig {
    RulesConfig {
        enabled: enabled.iter().map(|s| s.to_string()).collect(),
        disabled: disabled.iter().map(|s| s.to_string()).collect(),
        max_output_lines: None,
    }
}

#[test]
fn default_rules_follow_the_policy_table() {
    use RuleId::*;
    assert_eq!(
        rules(&default_rules(PolicyLevel::Safe)),
        [CollapseRepeatedLines]
    );
    for level in [PolicyLevel::Balanced, PolicyLevel::Advanced] {
        assert_eq!(
            rules(&default_rules(level)),
            [
                CollapseRepeatedLines,
                CollapseDuplicateDiagnostics,
                LimitOutputLength
            ]
        );
    }
}

#[test]
fn enabled_adds_to_the_level_defaults() {
    let set = effective_rules(PolicyLevel::Safe, &config(&["limit-output-length"], &[]));

    assert_eq!(
        rules(&set),
        [RuleId::CollapseRepeatedLines, RuleId::LimitOutputLength]
    );
}

#[test]
fn disabled_removes_from_the_level_defaults() {
    let set = effective_rules(
        PolicyLevel::Balanced,
        &config(&[], &["collapse-duplicate-diagnostics"]),
    );

    assert_eq!(
        rules(&set),
        [RuleId::CollapseRepeatedLines, RuleId::LimitOutputLength]
    );
    assert!(set.contains(RuleId::LimitOutputLength));
    assert!(!set.contains(RuleId::CollapseDuplicateDiagnostics));
}

#[test]
fn rule_ids_ignore_case_and_surrounding_spaces() {
    assert_eq!(
        RuleId::from_config(" Limit-Output-Length "),
        Some(RuleId::LimitOutputLength)
    );
    assert_eq!(RuleId::from_config("nope"), None);
}

#[test]
fn protection_rules_are_protection() {
    for &rule in RuleId::ALL {
        let expected = match rule {
            RuleId::PreserveErrorsAndPaths | RuleId::PreserveTestFailures => RuleKind::Protection,
            _ => RuleKind::Filtering,
        };
        assert_eq!(rule.kind(), expected, "{rule:?}");
    }
}

#[test]
fn rule_sets_never_contain_protection_rules() {
    let set = effective_rules(
        PolicyLevel::Advanced,
        &config(&["preserve-errors-and-paths"], &[]),
    );

    assert!(set.iter().all(|r| r.kind() == RuleKind::Filtering));
}
