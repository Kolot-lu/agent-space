//! Derived code-map types keyed by git blob hashes.

use crate::{DomainError, ProjectId, RepoId};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use time::OffsetDateTime;

/// Git object id: 40 (SHA-1) or 64 (SHA-256) lowercase hex characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BlobHash(String);

impl BlobHash {
    /// Validates and wraps a git object id.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the value is not 40 or 64 lowercase hex characters.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        if is_blob_hash(&value) {
            Ok(Self(value))
        } else {
            Err(DomainError::Invalid {
                field: "blob",
                reason: "must be 40 or 64 lowercase hex characters",
            })
        }
    }

    /// Returns the inner hex string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for BlobHash {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for BlobHash {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

fn is_blob_hash(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

/// Source language recognised by the code indexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Rust source (`.rs`).
    Rust,
    /// TypeScript source (`.ts`).
    TypeScript,
    /// TypeScript with JSX (`.tsx`).
    Tsx,
    /// JavaScript source (`.js`).
    JavaScript,
    /// Python source (`.py`).
    Python,
}

/// Kind of a code-map symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    /// A module or namespace.
    Module,
    /// A struct definition.
    Struct,
    /// An enum definition.
    Enum,
    /// A trait definition.
    Trait,
    /// An interface definition.
    Interface,
    /// A class definition.
    Class,
    /// A type alias.
    TypeAlias,
    /// A free function.
    Function,
    /// A method on a type.
    Method,
    /// A constant or static.
    Const,
    /// A UI component.
    Component,
    /// Any other definition.
    Other,
}

impl SymbolKind {
    /// Snake-case name, matching this type's serde representation.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Struct => "struct",
            Self::Enum => "enum",
            Self::Trait => "trait",
            Self::Interface => "interface",
            Self::Class => "class",
            Self::TypeAlias => "type_alias",
            Self::Function => "function",
            Self::Method => "method",
            Self::Const => "const",
            Self::Component => "component",
            Self::Other => "other",
        }
    }
}

/// One definition extracted from a source file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    /// Unqualified name.
    pub name: String,
    /// Qualified name (`module::Type::method` / `Class.method`).
    pub qualified: String,
    /// Symbol kind.
    pub kind: SymbolKind,
    /// Repo-relative path with `/` separators.
    pub path: String,
    /// Repository that owns this symbol; `None` until the index assigns it.
    #[serde(default)]
    pub repo: Option<RepoId>,
    /// First source line (1-based).
    pub line_start: u32,
    /// Last source line (1-based).
    pub line_end: u32,
    /// One-line signature, at most 300 characters.
    pub signature: String,
    /// First documentation paragraph, at most 300 characters.
    pub doc: Option<String>,
    /// Body truncated to 1600 bytes at a character boundary.
    pub body: String,
    /// Rank in `0.0..=1.0`; `0.0` until ranked.
    pub rank: f64,
}

/// Symbols and referenced identifiers of one file at a blob hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileIndex {
    /// Repo-relative path with `/` separators.
    pub path: String,
    /// Repository that owns this file; `None` until the index assigns it.
    #[serde(default)]
    pub repo: Option<RepoId>,
    /// Blob hash of the indexed bytes.
    pub blob: BlobHash,
    /// Detected language.
    pub language: Language,
    /// Definitions in the file.
    pub symbols: Vec<Symbol>,
    /// Identifiers referenced by the file.
    pub references: Vec<String>,
}

/// Cached LLM summary of a module folder, or of the whole project when `path` is empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleSummary {
    /// Owning project.
    pub project: ProjectId,
    /// Repository the summary was generated from.
    pub repo: RepoId,
    /// Repo-relative folder path; `""` is the project overview.
    pub path: String,
    /// Summary text.
    pub text: String,
    /// Git tree hash the summary was generated from.
    pub source_hash: String,
    /// Generation time.
    pub generated_at: OffsetDateTime,
}

/// A stored summary plus whether the current tree hash still matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryView {
    /// Stored summary.
    pub summary: ModuleSummary,
    /// True when the folder tree hash no longer matches [`ModuleSummary::source_hash`].
    pub stale: bool,
}

/// Ranked signature slice of the code map, trimmed to a token budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodeMapSlice {
    /// Optional path prefix the slice was filtered by.
    pub path: Option<String>,
    /// Symbols ordered by rank descending; signatures only.
    pub symbols: Vec<Symbol>,
    /// Estimated tokens of the rendered slice.
    pub tokens: u32,
    /// True when some symbols were omitted for the budget.
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    use super::SymbolKind;

    #[test]
    fn symbol_kind_label_matches_serde() {
        let kinds = [
            SymbolKind::Module,
            SymbolKind::Struct,
            SymbolKind::Enum,
            SymbolKind::Trait,
            SymbolKind::Interface,
            SymbolKind::Class,
            SymbolKind::TypeAlias,
            SymbolKind::Function,
            SymbolKind::Method,
            SymbolKind::Const,
            SymbolKind::Component,
            SymbolKind::Other,
        ];
        for kind in kinds {
            let serde = serde_json::to_value(kind).expect("serde");
            assert_eq!(kind.label(), serde.as_str().expect("string"));
        }
    }
}
