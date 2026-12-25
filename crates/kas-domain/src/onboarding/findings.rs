//! Typed results of a repository onboarding scan.

use super::icons::IconFound;
use crate::RuleFileFormat;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Everything an onboarding pass can learn from a folder without a model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoFindings {
    /// Repository root that was scanned.
    pub root: PathBuf,
    /// Git remotes and default branch, when `.git` is present.
    pub git: Option<GitInfo>,
    /// Language manifests.
    pub stack: Vec<StackItem>,
    /// Rule files.
    pub rule_files: Vec<RuleFileFound>,
    /// `.env*` files with key names only.
    pub env_files: Vec<EnvFileFound>,
    /// MCP configs with server names only.
    pub mcp_configs: Vec<McpConfigFound>,
    /// Skill folders.
    pub skills: Vec<SkillFound>,
    /// Plan-like markdown files.
    pub plan_files: Vec<PlanFileFound>,
    /// Inferred test/lint/build/format commands.
    pub commands: Vec<CommandFound>,
    /// Logo and icon files, best candidate first.
    #[serde(default)]
    pub icons: Vec<IconFound>,
    /// True when the walk stopped at the entry cap.
    pub truncated: bool,
}

/// Git remotes and default branch discovered from on-disk metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitInfo {
    /// Branch named by `HEAD`, when it is a symbolic ref.
    pub default_branch: Option<String>,
    /// Remote name and URL with userinfo stripped.
    pub remotes: Vec<(String, String)>,
}

/// Ecosystem identified by a manifest file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackKind {
    /// `Cargo.toml`.
    Rust,
    /// `package.json`.
    Node,
    /// `pyproject.toml` or `requirements.txt`.
    Python,
    /// `go.mod`.
    Go,
    /// `pom.xml` or `build.gradle*`.
    JavaKotlin,
    /// `Package.swift`.
    Swift,
    /// `Gemfile`.
    Ruby,
    /// `composer.json`.
    Php,
    /// `*.csproj` or `*.sln`.
    Dotnet,
}

/// One discovered manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackItem {
    /// Ecosystem.
    pub kind: StackKind,
    /// Manifest path relative to the repository root.
    pub manifest: PathBuf,
    /// Package or module name when the manifest carries one.
    pub name: Option<String>,
}

/// A rules file found in the repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleFileFound {
    /// Path relative to the repository root.
    pub path: PathBuf,
    /// Known format, or `None` for Copilot instructions.
    pub format: Option<RuleFileFormat>,
}

/// A discovered environment file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvFileFound {
    /// Path relative to the repository root.
    pub path: PathBuf,
    /// Environment label (`default`, `test`, …).
    pub env: String,
    /// True for `.example` / `.sample` / `.template` / `.dist` files.
    pub example: bool,
    /// Variable names with a non-empty value (every name in example files), sorted.
    pub keys: Vec<String>,
    /// Variable names whose value is empty (`KEY=`), sorted. Never offered for import.
    #[serde(default)]
    pub empty_keys: Vec<String>,
    /// Lines the dotenv parser skipped.
    pub skipped_lines: usize,
    /// True when onboarding offered this file for a secrets import.
    #[serde(default)]
    pub offered: bool,
    /// Why onboarding did not offer this file, when it did not.
    #[serde(default)]
    pub skip_reason: Option<EnvSkipReason>,
}

impl EnvFileFound {
    /// Key names of dotenv `text` found at `path` (file name `name`). Values are dropped here.
    #[must_use]
    pub fn from_dotenv(path: PathBuf, name: &str, text: &str) -> Self {
        let parsed = crate::parse_dotenv(text);
        let mut last: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
        for (key, value) in parsed.entries {
            last.insert(key, value.is_empty());
        }
        // Example files are placeholders: every name is listed, none is imported.
        let example = crate::is_example_env_file(name);
        let (empty, filled): (Vec<_>, Vec<_>) =
            last.into_iter().partition(|(_, empty)| *empty && !example);
        let keys = filled.into_iter().map(|(key, _)| key).collect();
        let empty_keys = empty.into_iter().map(|(key, _)| key).collect();
        Self {
            path,
            env: crate::env_label_for_file(name),
            example,
            keys,
            empty_keys,
            skipped_lines: parsed.skipped_lines,
            offered: false,
            skip_reason: None,
        }
    }
}

/// Why an environment file was not offered for import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvSkipReason {
    /// `.example` / `.sample` / `.template` / `.dist` file: placeholders, not values.
    Example,
    /// The file has no keys.
    NoKeys,
    /// No key is a valid secret name.
    InvalidKeys,
    /// The environment label from the file name is not valid.
    InvalidEnv,
    /// Every key is already in the vault.
    AlreadyImported,
    /// Every key has an empty value.
    EmptyValues,
}

impl EnvSkipReason {
    /// Short human text for notes and findings.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Example => "example file",
            Self::NoKeys => "no keys",
            Self::InvalidKeys => "no valid key names",
            Self::InvalidEnv => "invalid environment name",
            Self::AlreadyImported => "all keys already imported",
            Self::EmptyValues => "every value is empty",
        }
    }
}

/// An MCP configuration file and the server names it declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpConfigFound {
    /// Path relative to the repository root.
    pub path: PathBuf,
    /// Keys of `mcpServers` or `servers`.
    pub servers: Vec<String>,
}

/// A skill folder discovered under a known skills root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillFound {
    /// Folder that contains `SKILL.md`, relative to the repository root.
    pub path: PathBuf,
    /// `name` from front matter.
    pub name: Option<String>,
    /// `description` from front matter.
    pub description: Option<String>,
}

/// A markdown file that looks like a project plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanFileFound {
    /// Path relative to the repository root.
    pub path: PathBuf,
    /// Score 0–100; only files scoring at least 40 are kept.
    pub score: u8,
    /// ATX heading count.
    pub headings: usize,
    /// `- [ ]` / `- [x]` item count.
    pub checkboxes: usize,
}

/// Kind of project command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandKind {
    /// Test runner.
    Test,
    /// Linter or `check` target.
    Lint,
    /// Build.
    Build,
    /// Formatter.
    Format,
}

/// One inferred command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandFound {
    /// Command class.
    pub kind: CommandKind,
    /// Shell-free command line to run.
    pub command: String,
    /// Manifest the command came from, relative to the repository root.
    pub source: PathBuf,
}
