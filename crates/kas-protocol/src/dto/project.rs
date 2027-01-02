//! Project DTO on the wire.

use crate::ids::{ProjectId, RepoId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a role may do with a repository (wire form of the Write / Read / None matrix cell).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RepoAccess {
    /// Own branch in the repo, reviewed and merged.
    Write,
    /// Read-only snapshot.
    Read,
    /// No access.
    None,
}

/// A git repository attached to a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectRepo {
    /// Repo id.
    pub id: RepoId,
    /// Display name.
    pub name: String,
    /// Absolute path on the daemon host.
    pub path: String,
    /// Default branch.
    pub default_branch: String,
    /// Roles assigned to this repository.
    #[serde(default)]
    #[ts(as = "Option<Vec<String>>")]
    #[ts(optional)]
    pub roles: Vec<String>,
    /// Whether this is the project's primary repository.
    #[serde(default)]
    #[ts(as = "Option<bool>")]
    #[ts(optional)]
    pub primary: bool,
    /// Roles with read-only access.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>")]
    #[ts(optional)]
    pub readers: Vec<String>,
    /// Roles explicitly refused access. A role in none of `roles`, `readers` and `denied`
    /// gets the default: Write on the primary repo when it writes nowhere, else None.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>")]
    #[ts(optional)]
    pub denied: Vec<String>,
    /// Optional remote URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remote: Option<String>,
    /// Merge checks that opt this repository into the merge queue.
    #[serde(default)]
    #[ts(as = "Option<Vec<crate::dto::MergeCheckDto>>")]
    #[ts(optional)]
    pub merge_checks: Vec<crate::dto::MergeCheckDto>,
}

/// Palette key for emoji project icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum IconColor {
    /// Neutral gray.
    Gray,
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Amber.
    Amber,
    /// Green.
    Green,
    /// Teal.
    Teal,
    /// Blue.
    Blue,
    /// Indigo.
    Indigo,
    /// Purple.
    Purple,
    /// Pink.
    Pink,
}

/// Visual identity of a project on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectIcon {
    /// First letter of the name, drawn by the UI.
    Monogram,
    /// Single-grapheme emoji on a palette colour.
    Emoji {
        /// One grapheme.
        emoji: String,
        /// Background palette key.
        color: IconColor,
    },
    /// Image served through the app data URL scheme.
    Image {
        /// `kas-data://projects/<id>/icon.<ext>`.
        url: String,
    },
}

/// Where agents edit files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum IsolationMode {
    /// Agent cwd is the project root.
    InPlace,
    /// One git worktree per agent.
    Worktrees,
}

/// A detected git repository from a folder scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DetectedRepo {
    /// Absolute path.
    pub path: String,
    /// Default branch when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub default_branch: Option<String>,
    /// Whether `HEAD` resolves.
    pub has_commits: bool,
    /// Origin URL with credentials stripped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remote: Option<String>,
}

/// Folder scan result for the new-project sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FolderScan {
    /// Canonical absolute root path.
    pub root: String,
    /// Whether the root itself is a git repository.
    pub root_is_repo: bool,
    /// Detected repos (root first when applicable).
    pub repos: Vec<DetectedRepo>,
    /// Non-hidden files outside repos.
    pub has_other_files: bool,
}

/// Optional icon on create/update commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectIconInput {
    /// Monogram.
    Monogram,
    /// Emoji icon.
    Emoji {
        /// One grapheme.
        emoji: String,
        /// Palette colour.
        color: IconColor,
    },
}

/// Project as sent to and from the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Project {
    /// Project id.
    pub id: ProjectId,
    /// Display name.
    pub name: String,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// Absolute project folder.
    pub root: String,
    /// Optional short description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// Visual identity.
    pub icon: ProjectIcon,
    /// Agent isolation mode.
    pub isolation: IsolationMode,
    /// Whether the coordinator may edit name, description and icon.
    pub coordinator_can_edit_identity: bool,
    /// Repositories attached to the project. The primary repo is the one with `primary`.
    pub repos: Vec<ProjectRepo>,
    /// Absolute storage-zone override; omitted when the zone is `<root>/.kas`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub storage_path: Option<String>,
    /// Set when the project moved to another device; the project is read-only here then.
    /// Omitted by older daemons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub moved: Option<super::ProjectMovedDto>,
}
