//! Path component checks shared by command cwd and provider install roots.

use std::path::{Component, Path};

/// True when `path` contains a `.` or `..` component.
pub(crate) fn has_dot_components(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
}
