//! Path helpers for app-managed provider installs.

use std::path::{Component, Path};

/// True when `path` is inside the app-managed providers tree.
///
/// Rejects paths that contain `..` (or `.` when the platform preserves it) so a joined
/// `version` of `..` cannot slip past a naive `starts_with` check.
#[must_use]
pub(crate) fn is_under_providers_root(path: &Path, providers_root: &Path) -> bool {
    if has_dot_components(path) || has_dot_components(providers_root) {
        return false;
    }
    path.starts_with(providers_root)
}

fn has_dot_components(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
}

#[cfg(test)]
mod tests {
    use super::is_under_providers_root;
    use std::path::Path;

    #[test]
    fn accepts_nested_version() {
        let root = Path::new("/data/providers");
        assert!(is_under_providers_root(
            Path::new("/data/providers/claude/1.0.0"),
            root
        ));
    }

    #[test]
    fn rejects_parent_dir_component() {
        let root = Path::new("/data/providers");
        assert!(!is_under_providers_root(
            Path::new("/data/providers/claude/../other"),
            root
        ));
        assert!(!is_under_providers_root(
            Path::new("/data/providers/claude/.."),
            root
        ));
    }
}
