//! Partial updates for project identity fields.

use crate::{ProjectDescription, ProjectIcon, ProjectName};

use std::path::PathBuf;

/// Patch for name, description, icon and storage path. Each `Option` field replaces when `Some`;
/// `description: Some(None)` clears the description; `storage_path: Some(None)` clears the override.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectPatch {
    /// New display name.
    pub name: Option<ProjectName>,
    /// New description, or `Some(None)` to clear.
    #[allow(clippy::option_option)]
    pub description: Option<Option<ProjectDescription>>,
    /// New icon.
    pub icon: Option<ProjectIcon>,
    /// New storage-zone override, or `Some(None)` to use `<root>/.kas`.
    #[allow(clippy::option_option)]
    pub storage_path: Option<Option<PathBuf>>,
}
