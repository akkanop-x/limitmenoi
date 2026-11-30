use super::*;

fn load(toml: &str) -> Result<Config, ConfigError> {
    Config::from_toml("test.toml", toml)
}

fn invalid_key(result: Result<Config, ConfigError>) -> String {
    match result {
        Err(ConfigError::Invalid { key, .. }) => key,
        other => panic!("expected ConfigError::Invalid, got {other:?}"),
    }
}

fn layers(sources: &[&'static str]) -> Result<Config, ConfigError> {
    let layers: Vec<_> = sources
        .iter()
        .enumerate()
        .map(|(i, toml)| ConfigLayer {
            name: ["first", "second", "third"][i],
            toml,
        })
        .collect();
    Config::from_layers(&layers)
}

// --- defaults -------------------------------------------------------------

#[test]
fn shipped_default_toml_matches_built_in_defaults() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/default.toml");
    let text = std::fs::read_to_string(path).expect("config/default.toml exists");

    assert_eq!(Config::from_toml(path, &text).unwrap(), Config::default());
}

#[test]
fn empty_source_yields_defaults() {
    assert_eq!(load("").unwrap(), Config::default());
}

#[test]
fn defaults_are_safe_and_local_first() {
    let c = Config::default();

    assert_eq!(c.policy.level, PolicyLevel::Safe);
    assert_eq!(c.transport.mode, TransportMode::Ipc);
    assert_eq!(c.transport.http_bind, "127.0.0.1");
    assert!(!c.security.allow_network);
    assert!(!c.storage.persist_content);
    assert!(c.logging.redact_sensitive);
    assert!(c.analytics.exclude_sensitive);
    assert!(!c.analytics.store_command_metadata);
    assert!(c.adapters.values().all(|a| !a.enabled));
    c.validate().unwrap();
}

#[test]
fn retention_defaults_follow_oq_11() {
    let c = Config::default();

    assert_eq!(c.session.retention, ConfigDuration::from_days(7));
    assert_eq!(c.analytics.retention, ConfigDuration::from_days(30));
}

#[test]
fn unmeasured_limits_are_unset_by_default() {
    let c = Config::default();

    assert_eq!(c.service.optimization_timeout, None);
    assert_eq!(c.security.max_input_bytes, None);
    assert_eq!(c.security.max_concurrent_requests, None);
    assert_eq!(c.rules.max_output_lines, None);
    assert_eq!(c.transport.http_port, None);
}

// --- parsing --------------------------------------------------------------

#[test]
fn parses_every_section() {
    let c = load(
        r#"
        [service]
        log_level = "debug"
        optimization_timeout = "2s"
        [transport]
        mode = "both"
        http_port = 4000
        [policy]
        level = "balanced"
        [policy.exclusions]
        paths = ["secrets/**"]
        content_kinds = ["build_log", "test_result"]
        [rules]
        disabled = ["collapse-repeated-lines"]
        max_output_lines = 200
        [dedup]
        scope = "session"
        [estimator]
        strategy = "heuristic"
        [session]
        retention = "1d"
        [storage]
        persist_content = true
        [analytics]
        enabled = false
        [security]
        max_input_bytes = 1048576
        [logging]
        format = "json"
        [adapters.claude_code]
        enabled = true
        policy_level = "advanced"
        [adapters.my_agent]
        enabled = true
        "#,
    )
    .unwrap();

    assert_eq!(c.service.log_level, LogLevel::Debug);
    assert_eq!(c.service.optimization_timeout, Some("2s".parse().unwrap()));
    assert_eq!(c.transport.mode, TransportMode::Both);
    assert_eq!(c.transport.http_port, Some(4000));
    assert_eq!(c.policy.level, PolicyLevel::Balanced);
    assert_eq!(c.policy.exclusions.paths, ["secrets/**"]);
    assert_eq!(
        c.policy.exclusions.content_kinds,
        [ContentKind::BuildLog, ContentKind::TestResult]
    );
    assert_eq!(c.rules.max_output_lines, Some(200));
    assert_eq!(c.dedup.scope, DedupScope::Session);
    assert_eq!(c.estimator.strategy, EstimatorStrategy::Heuristic);
    assert_eq!(c.session.retention, ConfigDuration::from_days(1));
    assert!(c.storage.persist_content);
    assert!(!c.analytics.enabled);
    assert_eq!(c.security.max_input_bytes, Some(1_048_576));
    assert_eq!(c.logging.format, LogFormat::Json);
    assert_eq!(
        c.adapters["claude_code"].policy_level,
        Some(PolicyLevel::Advanced)
    );
    assert!(c.adapters["my_agent"].enabled);
    assert!(
        !c.adapters["codex"].enabled,
        "untouched adapters keep defaults"
    );
}

#[test]
fn rejects_unknown_key_and_names_the_source() {
    let err = load("[policy]\nlvel = \"safe\"\n").unwrap_err();

    match &err {
        ConfigError::Parse { source, message } => {
            assert_eq!(source, "test.toml");
            assert!(message.contains("lvel"), "{message}");
        }
        other => panic!("expected Parse, got {other:?}"),
    }
}

#[test]
fn rejects_unknown_section() {
    assert!(matches!(
        load("[polcy]\nlevel = \"safe\"\n"),
        Err(ConfigError::Parse { .. })
    ));
}

#[test]
fn rejects_unknown_policy_level() {
    assert!(matches!(
        load("[policy]\nlevel = \"aggressive\"\n"),
        Err(ConfigError::Parse { .. })
    ));
}

#[test]
fn rejects_auth_until_oq_10_is_resolved() {
    assert!(load("[security]\nauth = \"token\"\n").is_err());
}

#[test]
fn rejects_negative_numbers() {
    assert!(load("[security]\nmax_input_bytes = -1\n").is_err());
}

#[test]
fn rejects_ambiguous_duration() {
    assert!(load("[session]\nretention = \"1m\"\n").is_err());
}

#[test]
fn rejects_invalid_toml_syntax() {
    assert!(matches!(load("[policy\n"), Err(ConfigError::Parse { .. })));
}

// --- layering -------------------------------------------------------------

#[test]
fn later_layer_overrides_key_by_key() {
    let c = layers(&[
        "[policy]\nlevel = \"balanced\"\n[dedup]\nexact = false\n",
        "[policy]\nlevel = \"advanced\"\n",
    ])
    .unwrap();

    assert_eq!(c.policy.level, PolicyLevel::Advanced);
    assert!(!c.dedup.exact, "keys the later layer omits are kept");
}

#[test]
fn exclusions_are_unioned_not_replaced() {
    let c = layers(&[
        "[policy.exclusions]\npaths = [\"a/**\"]\nprotected_patterns = [\"KEEP\"]\n",
        "[policy.exclusions]\npaths = [\"b/**\", \"a/**\"]\nprotected_patterns = []\n",
    ])
    .unwrap();

    assert_eq!(c.policy.exclusions.paths, ["a/**", "b/**"]);
    assert_eq!(c.policy.exclusions.protected_patterns, ["KEEP"]);
}

#[test]
fn sensitive_patterns_are_unioned() {
    let c = layers(&[
        "[security]\nsensitive_patterns = [\"one\"]\n",
        "[security]\nsensitive_patterns = [\"two\"]\n",
    ])
    .unwrap();

    assert_eq!(c.security.sensitive_patterns, ["one", "two"]);
}

#[test]
fn ordinary_arrays_are_replaced() {
    let c = layers(&[
        "[rules]\ndisabled = [\"limit-output-length\"]\n",
        "[rules]\ndisabled = [\"collapse-repeated-lines\"]\n",
    ])
    .unwrap();

    assert_eq!(c.rules.disabled, ["collapse-repeated-lines"]);
}

#[test]
fn layer_errors_name_the_failing_layer() {
    match layers(&["", "[bogus]\n"]) {
        Err(ConfigError::Parse { source, .. }) => assert_eq!(source, "second"),
        other => panic!("expected Parse error, got {other:?}"),
    }
}

// --- validation -----------------------------------------------------------

#[test]
fn rejects_non_loopback_bind_without_allow_network() {
    let key = invalid_key(load("[transport]\nhttp_bind = \"0.0.0.0\"\n"));

    assert_eq!(key, "transport.http_bind");
}

#[test]
fn allows_non_loopback_bind_with_allow_network() {
    load("[transport]\nhttp_bind = \"0.0.0.0\"\n[security]\nallow_network = true\n").unwrap();
}

#[test]
fn accepts_loopback_forms() {
    for bind in ["127.0.0.1", "::1", "localhost"] {
        load(&format!("[transport]\nhttp_bind = \"{bind}\"\n"))
            .unwrap_or_else(|e| panic!("{bind}: {e}"));
    }
}

#[test]
fn rejects_unparseable_bind_address() {
    let key = invalid_key(load("[transport]\nhttp_bind = \"example.com\"\n"));

    assert_eq!(key, "transport.http_bind");
}

#[test]
fn rejects_disabling_a_preservation_rule() {
    for rule in PRESERVATION_RULES {
        let key = invalid_key(load(&format!("[rules]\ndisabled = [\"{rule}\"]\n")));
        assert_eq!(key, "rules.disabled");
    }
}

#[test]
fn rejects_invalid_regex() {
    let key = invalid_key(load(
        "[policy.exclusions]\nprotected_patterns = [\"ok\", \"(\"]\n",
    ));
    assert_eq!(key, "policy.exclusions.protected_patterns[1]");

    let key = invalid_key(load("[security]\nsensitive_patterns = [\"[\"]\n"));
    assert_eq!(key, "security.sensitive_patterns[0]");
}

#[test]
fn rejects_zero_limits_and_durations() {
    let cases = [
        (
            "[security]\nmax_input_bytes = 0\n",
            "security.max_input_bytes",
        ),
        (
            "[security]\nmax_concurrent_requests = 0\n",
            "security.max_concurrent_requests",
        ),
        ("[rules]\nmax_output_lines = 0\n", "rules.max_output_lines"),
        ("[transport]\nhttp_port = 0\n", "transport.http_port"),
        (
            "[service]\noptimization_timeout = \"0s\"\n",
            "service.optimization_timeout",
        ),
        ("[session]\nretention = \"0d\"\n", "session.retention"),
        ("[analytics]\nretention = \"0d\"\n", "analytics.retention"),
    ];
    for (toml, expected) in cases {
        assert_eq!(invalid_key(load(toml)), expected, "{toml}");
    }
}

#[test]
fn error_messages_name_the_key() {
    let err = load("[transport]\nhttp_bind = \"0.0.0.0\"\n").unwrap_err();

    assert!(err.to_string().contains("transport.http_bind"), "{err}");
}

#[test]
fn preservation_rule_check_ignores_case_and_whitespace() {
    for rule in ["Preserve-Test-Failures", " preserve-errors-and-paths "] {
        let key = invalid_key(load(&format!("[rules]\ndisabled = [\"{rule}\"]\n")));
        assert_eq!(key, "rules.disabled", "{rule:?}");
    }
}

#[test]
fn unioned_arrays_are_deduplicated_within_a_single_layer() {
    let c = load("[policy.exclusions]\npaths = [\"a\", \"a\", \"b\"]\n").unwrap();

    assert_eq!(c.policy.exclusions.paths, ["a", "b"]);
}

#[test]
fn rejects_sensitive_pattern_matching_the_empty_string() {
    let key = invalid_key(load("[security]\nsensitive_patterns = [\"ok\", \"a*\"]\n"));

    assert_eq!(key, "security.sensitive_patterns[1]");
}

#[test]
fn rejects_a_relative_data_directory() {
    // The service and `data purge` could otherwise resolve it against
    // different working directories and see different databases.
    let key = invalid_key(load("[storage]\ndata_dir = \"relative/data\"\n"));

    assert_eq!(key, "storage.data_dir");
}

#[test]
fn accepts_an_absolute_data_directory() {
    let dir = std::env::temp_dir().join("limitmenoi-data");
    let toml = format!("[storage]\ndata_dir = {:?}\n", dir.to_str().unwrap());

    assert_eq!(load(&toml).unwrap().storage.data_dir, Some(dir));
}

#[test]
fn rejects_unknown_rule_ids() {
    assert_eq!(
        invalid_key(load("[rules]\nenabled = [\"nope\"]\n")),
        "rules.enabled"
    );
    assert_eq!(
        invalid_key(load("[rules]\ndisabled = [\"nope\"]\n")),
        "rules.disabled"
    );
}

#[test]
fn rejects_a_rule_both_enabled_and_disabled() {
    let toml = "[rules]\nenabled = [\"collapse-repeated-lines\"]\n\
                disabled = [\"Collapse-Repeated-Lines\"]\n";

    assert_eq!(invalid_key(load(toml)), "rules.enabled");
}

#[test]
fn invalid_protected_pattern_is_still_reported_with_its_index() {
    let key = invalid_key(load(
        "[policy.exclusions]\nprotected_patterns = [\"ok\", \"(\"]\n",
    ));

    assert_eq!(key, "policy.exclusions.protected_patterns[1]");
}

#[test]
fn rejects_a_protected_pattern_matching_the_empty_string() {
    let key = invalid_key(load(
        "[policy.exclusions]\nprotected_patterns = [\"ok\", \"a*\"]\n",
    ));

    assert_eq!(key, "policy.exclusions.protected_patterns[1]");
}

#[test]
fn rejects_an_empty_path_exclusion() {
    let key = invalid_key(load(
        "[policy.exclusions]\npaths = [\"secrets/**\", \"/\"]\n",
    ));

    assert_eq!(key, "policy.exclusions.paths[1]");
}
