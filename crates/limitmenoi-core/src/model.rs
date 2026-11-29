//! Shared domain types used across the pipeline.

use std::fmt;

use serde::Deserialize;

/// Optimization policy level. See `docs/architecture/subsystems/policy-engine.md`.
///
/// Written in configuration as `"safe"`, `"balanced"` or `"advanced"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PolicyLevel {
    /// Removes only clearly redundant information. The default.
    #[default]
    Safe,
    /// A middle ground between reduction and preservation.
    Balanced,
    /// Stronger reduction under user-defined policies.
    Advanced,
}

/// The kind of content an adapter delivers.
///
/// Written in configuration in snake case, for example `"build_log"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    /// Output of a terminal command.
    TerminalOutput,
    /// Compiler or build-tool log.
    BuildLog,
    /// Test-runner output.
    TestResult,
    /// Output of a code or text search.
    SearchResult,
    /// Contents of a file.
    FileContent,
    /// Other agent context.
    Context,
}

impl ContentKind {
    pub(crate) const ALL: [Self; 6] = [
        Self::TerminalOutput,
        Self::BuildLog,
        Self::TestResult,
        Self::SearchResult,
        Self::FileContent,
        Self::Context,
    ];

    /// The snake-case code used in configuration and storage.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TerminalOutput => "terminal_output",
            Self::BuildLog => "build_log",
            Self::TestResult => "test_result",
            Self::SearchResult => "search_result",
            Self::FileContent => "file_content",
            Self::Context => "context",
        }
    }

    /// The kind for a code from [`ContentKind::as_str`].
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == code)
    }
}

macro_rules! string_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            /// Wraps an identifier string.
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            /// The identifier as a string slice.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

string_id!(
    /// Identifier of one content item.
    ItemId
);
string_id!(
    /// Identifier of a LimitMeNoi session (see `session-manager.md`).
    SessionId
);

/// One unit of content submitted for optimization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentItem {
    /// Item identifier.
    pub id: ItemId,
    /// Session the item belongs to.
    pub session_id: SessionId,
    /// What kind of content this is.
    pub kind: ContentKind,
    /// The content itself.
    pub body: String,
}

/// A record of one operation a stage applied to the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedOperation {
    /// Name of the stage that applied the operation.
    pub stage: &'static str,
    /// Stable identifier of the operation (for example a rule ID).
    pub operation: String,
}
