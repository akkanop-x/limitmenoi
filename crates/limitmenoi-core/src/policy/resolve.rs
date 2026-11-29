//! Turns configuration into a [`ResolvedPolicy`] per item (pipeline stage 3,
//! Policy Resolve). Precedence: exclusion > protection > level.

use std::collections::BTreeMap;

use regex::Regex;

use super::glob::{CommandGlob, PathGlob};
use crate::config::{Config, ConfigError, RulesConfig};
use crate::model::{ContentItem, ContentKind, PolicyLevel};
use crate::rules::{ProtectedLines, RuleId, RuleSet, effective_rules, protect};

/// Which exclusion mechanism matched an item. Names the mechanism only,
/// never the content or the pattern's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exclusion {
    /// `[policy.exclusions].content_kinds`
    ContentKind,
    /// `[policy.exclusions].paths`
    Path,
    /// `[policy.exclusions].commands`
    Command,
    /// The policy could not be built, so nothing is modified (fail closed).
    PolicyUnavailable,
}

/// The policy every stage obeys for one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPolicy {
    /// The policy level for the item's adapter.
    pub level: PolicyLevel,
    /// The enabled filtering rules.
    pub rules: RuleSet,
    /// Set when the item must pass through unchanged.
    pub excluded: Option<Exclusion>,
    /// Lines no stage may lose or change.
    pub protected: ProtectedLines,
}

impl ResolvedPolicy {
    /// Whether the filtering rule `rule` is enabled.
    pub fn is_enabled(&self, rule: RuleId) -> bool {
        self.rules.contains(rule)
    }
}

/// Compiled policy configuration. Resolution is pure and deterministic.
#[derive(Debug, Clone)]
pub struct PolicyResolver {
    level: PolicyLevel,
    adapter_levels: BTreeMap<String, PolicyLevel>,
    rules: RulesConfig,
    content_kinds: Vec<ContentKind>,
    paths: Vec<PathGlob>,
    commands: Vec<CommandGlob>,
    protected_patterns: Vec<Regex>,
    /// Set when the configured policy could not be built: every item is
    /// excluded.
    unavailable: bool,
}

impl PolicyResolver {
    /// Compiles `config`'s policy. `Config::validate` calls this, so a
    /// validated configuration always yields a resolver.
    pub fn new(config: &Config) -> Result<PolicyResolver, ConfigError> {
        let exclusions = &config.policy.exclusions;
        let invalid = |key: String, message: String| ConfigError::Invalid { key, message };
        let paths = compile(&exclusions.paths, PathGlob::new, |i, e| {
            invalid(format!("policy.exclusions.paths[{i}]"), e)
        })?;
        let commands = compile(&exclusions.commands, CommandGlob::new, |i, e| {
            invalid(format!("policy.exclusions.commands[{i}]"), e)
        })?;
        let protected_patterns = compile(
            &exclusions.protected_patterns,
            |p| match Regex::new(p) {
                Ok(re) if re.is_match("") => {
                    Err("matches the empty string, which would protect every line".to_string())
                }
                Ok(re) => Ok(re),
                Err(e) => Err(e.to_string()),
            },
            |i, e| invalid(format!("policy.exclusions.protected_patterns[{i}]"), e),
        )?;
        Ok(Self {
            level: config.policy.level,
            adapter_levels: config
                .adapters
                .iter()
                .filter_map(|(name, adapter)| adapter.policy_level.map(|l| (name.clone(), l)))
                .collect(),
            rules: config.rules.clone(),
            content_kinds: exclusions.content_kinds.clone(),
            paths,
            commands,
            protected_patterns,
            unavailable: false,
        })
    }

    /// A resolver with no configuration: `level`, its default rules, the
    /// built-in protection rules, and no exclusions.
    pub fn fixed(level: PolicyLevel) -> PolicyResolver {
        Self {
            level,
            adapter_levels: BTreeMap::new(),
            rules: RulesConfig::default(),
            content_kinds: Vec::new(),
            paths: Vec::new(),
            commands: Vec::new(),
            protected_patterns: Vec::new(),
            unavailable: false,
        }
    }

    /// A resolver for a policy that could not be built: every item is
    /// excluded with [`Exclusion::PolicyUnavailable`], so no stage modifies
    /// anything the user may have excluded.
    pub fn unavailable(level: PolicyLevel) -> PolicyResolver {
        Self {
            unavailable: true,
            ..Self::fixed(level)
        }
    }

    /// The policy for `item`. The adapter is the session ID's prefix before
    /// the first `:`; its `policy_level`, if set, overrides `policy.level`.
    pub fn resolve(&self, item: &ContentItem) -> ResolvedPolicy {
        let level = item
            .session_id
            .as_str()
            .split_once(':')
            .and_then(|(adapter, _)| self.adapter_levels.get(adapter))
            .copied()
            .unwrap_or(self.level);
        let excluded = self.exclusion(item);
        // An excluded item reaches no stage, so its protection is not needed.
        let protected = match excluded {
            Some(_) => ProtectedLines::default(),
            None => protect(&item.body, &self.protected_patterns),
        };
        ResolvedPolicy {
            level,
            rules: effective_rules(level, &self.rules),
            excluded,
            protected,
        }
    }

    fn exclusion(&self, item: &ContentItem) -> Option<Exclusion> {
        if self.unavailable {
            return Some(Exclusion::PolicyUnavailable);
        }
        if self.content_kinds.contains(&item.kind) {
            return Some(Exclusion::ContentKind);
        }
        let source = &item.source;
        if let Some(path) = &source.path {
            if self.paths.iter().any(|glob| glob.is_match(path)) {
                return Some(Exclusion::Path);
            }
        }
        if let Some(command) = &source.command {
            if self.commands.iter().any(|glob| glob.is_match(command)) {
                return Some(Exclusion::Command);
            }
        }
        None
    }
}

/// Compiles every pattern, reporting the first failure with its index.
fn compile<T>(
    patterns: &[String],
    build: impl Fn(&str) -> Result<T, String>,
    error: impl Fn(usize, String) -> ConfigError,
) -> Result<Vec<T>, ConfigError> {
    patterns
        .iter()
        .enumerate()
        .map(|(i, pattern)| build(pattern).map_err(|e| error(i, e)))
        .collect()
}
