//! Pieces shared by the fixtures that wrap a `ServiceBundle`.

use kas_app::testing::write_bare_git_dir;

/// A temp dir with a minimal `.git` on `main`.
pub(crate) fn git_dir() -> tempfile::TempDir {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    git
}

/// Implements `Deref<Target = ServiceBundle>` for a fixture with a `bundle` field.
macro_rules! deref_to_bundle {
    ($fx:ty) => {
        impl std::ops::Deref for $fx {
            type Target = kas_app::testing::ServiceBundle;

            fn deref(&self) -> &Self::Target {
                &self.bundle
            }
        }
    };
}

pub(crate) use deref_to_bundle;
