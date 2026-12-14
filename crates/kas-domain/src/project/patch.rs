//! Partial updates for project identity fields.

use crate::{ProjectDescription, ProjectIcon, ProjectName};

/// Patch for name, description and icon. Each `Option` field replaces when `Some`;
/// `description: Some(None)` clears the description.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectPatch {
    /// New display name.
    pub name: Option<ProjectName>,
    /// New description, or `Some(None)` to clear.
    #[allow(clippy::option_option)]
    pub description: Option<Option<ProjectDescription>>,
    /// New icon.
    pub icon: Option<ProjectIcon>,
}
