//! The rule catalogue (`docs/architecture/subsystems/rule-engine.md`) and
//! which rules are enabled at each policy level
//! (`docs/architecture/subsystems/policy-engine.md`).
//!
//! Filtering rules reduce content and can be enabled or disabled.
//! Protection rules mark lines that must survive every filtering rule; they
//! always run and never appear in a [`RuleSet`].

mod protect;

use std::collections::BTreeSet;

use crate::config::RulesConfig;
use crate::model::PolicyLevel;

pub use protect::{ProtectedLines, protect};

code_enum! {
    /// A rule, by its configuration ID.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum RuleId {
        /// Identical consecutive lines become one line and a marker.
        CollapseRepeatedLines => "collapse-repeated-lines",
        /// Identical diagnostics become one entry, a count and locations.
        CollapseDuplicateDiagnostics => "collapse-duplicate-diagnostics",
        /// Long output keeps head and tail around an elision marker.
        LimitOutputLength => "limit-output-length",
        /// Protects error/warning lines, stack frames and paths with lines.
        PreserveErrorsAndPaths => "preserve-errors-and-paths",
        /// Protects failing tests, assertions and failure summaries.
        PreserveTestFailures => "preserve-test-failures",
    }
}

/// Whether a rule reduces content or protects it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// Reduces content; enabled per level and by `[rules]`.
    Filtering,
    /// Marks protected lines; always on.
    Protection,
}

impl RuleId {
    /// The rule's kind.
    pub const fn kind(self) -> RuleKind {
        match self {
            Self::PreserveErrorsAndPaths | Self::PreserveTestFailures => RuleKind::Protection,
            Self::CollapseRepeatedLines
            | Self::CollapseDuplicateDiagnostics
            | Self::LimitOutputLength => RuleKind::Filtering,
        }
    }

    /// The rule a configuration entry names, ignoring ASCII case and
    /// surrounding whitespace.
    pub fn from_config(name: &str) -> Option<RuleId> {
        Self::parse(&name.trim().to_ascii_lowercase())
    }
}

/// A set of enabled filtering rules.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuleSet(BTreeSet<RuleId>);

impl RuleSet {
    /// Whether `rule` is enabled.
    pub fn contains(&self, rule: RuleId) -> bool {
        self.0.contains(&rule)
    }

    /// The enabled rules, in catalogue order.
    pub fn iter(&self) -> impl Iterator<Item = RuleId> + '_ {
        self.0.iter().copied()
    }
}

/// The filtering rules enabled by default at `level` (policy-engine.md,
/// Behavior by Policy Level).
pub fn default_rules(level: PolicyLevel) -> RuleSet {
    let rules: &[RuleId] = match level {
        PolicyLevel::Safe => &[RuleId::CollapseRepeatedLines],
        PolicyLevel::Balanced | PolicyLevel::Advanced => &[
            RuleId::CollapseRepeatedLines,
            RuleId::CollapseDuplicateDiagnostics,
            RuleId::LimitOutputLength,
        ],
    };
    RuleSet(rules.iter().copied().collect())
}

/// The enabled filtering rules: the level's defaults, plus `rules.enabled`,
/// minus `rules.disabled`. Unknown IDs and protection rules are ignored here
/// (configuration validation rejects unknown IDs).
pub fn effective_rules(level: PolicyLevel, config: &RulesConfig) -> RuleSet {
    let named = |names: &[String]| -> BTreeSet<RuleId> {
        names
            .iter()
            .filter_map(|name| RuleId::from_config(name))
            .filter(|rule| rule.kind() == RuleKind::Filtering)
            .collect()
    };
    let mut rules = default_rules(level).0;
    rules.extend(named(&config.enabled));
    for rule in named(&config.disabled) {
        rules.remove(&rule);
    }
    RuleSet(rules)
}

#[cfg(test)]
mod tests;
