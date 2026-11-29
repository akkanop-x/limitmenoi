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

code_enum! {
    /// The kind of content an adapter delivers.
    ///
    /// Written in configuration in snake case, for example `"build_log"`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ContentKind {
        /// Output of a terminal command.
        TerminalOutput => "terminal_output",
        /// Compiler or build-tool log.
        BuildLog => "build_log",
        /// Test-runner output.
        TestResult => "test_result",
        /// Output of a code or text search.
        SearchResult => "search_result",
        /// Contents of a file.
        FileContent => "file_content",
        /// Other agent context.
        Context => "context",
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
    /// Where the content came from, when the adapter knows.
    pub source: ItemSource,
}

/// Where an item's content came from. Used by path and command exclusions;
/// each field is `None` when the adapter does not know it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ItemSource {
    /// The command that produced the output, as the adapter received it.
    pub command: Option<String>,
    /// The file the content belongs to (absolute or relative).
    pub path: Option<String>,
}

/// A record of one operation a stage applied to the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedOperation {
    /// Name of the stage that applied the operation.
    pub stage: &'static str,
    /// Stable identifier of the operation (for example a rule ID).
    pub operation: String,
}
