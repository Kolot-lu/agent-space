//! Onboarding findings DTOs. Env files carry key names only.

use crate::dto::RuleFileFormat;
use crate::ids::{ChangesetId, RepoId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Ecosystem identified by a manifest file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum OnboardingStackKindDto {
    /// Rust crate.
    Rust,
    /// Node package.
    Node,
    /// Python project.
    Python,
    /// Go module.
    Go,
    /// Java or Kotlin project.
    JavaKotlin,
    /// Swift package.
    Swift,
    /// Ruby gem.
    Ruby,
    /// PHP package.
    Php,
    /// .NET project.
    Dotnet,
}

/// One discovered language manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OnboardingStackItemDto {
    /// Ecosystem.
    pub kind: OnboardingStackKindDto,
    /// Manifest path relative to the repository root.
    pub manifest: String,
    /// Package or module name when the manifest carries one.
    pub name: Option<String>,
}

/// A rules file found during onboarding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OnboardingRuleFileDto {
    /// Path relative to the repository root.
    pub path: String,
    /// Known format, or `None` for Copilot instructions.
    pub format: Option<RuleFileFormat>,
}

/// An `.env*` file found during onboarding. Key names only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OnboardingEnvFileDto {
    /// Path relative to the repository root.
    pub path: String,
    /// Environment label (`default`, `test`, …).
    pub env: String,
    /// True for example/sample/template/dist files.
    pub example: bool,
    /// Variable names found in the file.
    pub keys: Vec<String>,
    /// Lines the dotenv parser skipped.
    pub skipped_lines: usize,
}

/// A markdown file that looks like a project plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OnboardingPlanFileDto {
    /// Path relative to the repository root.
    pub path: String,
    /// Score 0–100.
    pub score: u8,
    /// ATX heading count.
    pub headings: usize,
    /// Checklist item count.
    pub checkboxes: usize,
}

/// Findings for one repository of an onboarding changeset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoOnboardingFindingsDto {
    /// Repository that was scanned.
    pub repo: RepoId,
    /// Language manifests.
    pub stack: Vec<OnboardingStackItemDto>,
    /// Rule files.
    pub rule_files: Vec<OnboardingRuleFileDto>,
    /// `.env*` file names with key names only.
    pub env_files: Vec<OnboardingEnvFileDto>,
    /// Plan-like markdown files.
    pub plan_files: Vec<OnboardingPlanFileDto>,
    /// True when the walk stopped at the entry cap.
    pub truncated: bool,
}

/// Stored onboarding findings for one changeset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OnboardingFindingsDto {
    /// Onboarding changeset id.
    pub id: ChangesetId,
    /// Findings, one entry per scanned repo.
    pub repos: Vec<RepoOnboardingFindingsDto>,
}
