//! Folder access for choosing project folders on this device: browsing, creating and cloning
//! stay inside the daemon user's home folder and the project storage zones.

use kas_app::ports::{GitSetupPort, RepoCloner};
use kas_app::{AppError, AppResult};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

const NAME_MAX_BYTES: usize = 255;

/// What the UI may browse or clone into, plus the device's git (cloner and setup).
pub struct DeviceFolders {
    home: PathBuf,
    cloner: Option<Arc<dyn RepoCloner>>,
    git_setup: Option<Arc<dyn GitSetupPort>>,
}

/// One sub-folder found by [`DeviceFolders::list`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DirItem {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) is_git: bool,
}

/// Folders of one listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listing {
    pub(crate) path: PathBuf,
    pub(crate) parent: Option<PathBuf>,
    pub(crate) entries: Vec<DirItem>,
}

impl DeviceFolders {
    /// `home` is the daemon user's home folder. Without a cloner, cloning is refused.
    #[must_use]
    pub fn new(home: PathBuf) -> Self {
        Self {
            home,
            cloner: None,
            git_setup: None,
        }
    }

    /// Adds the cloner that runs `git clone` on this device.
    #[must_use]
    pub fn with_cloner(mut self, cloner: Arc<dyn RepoCloner>) -> Self {
        self.cloner = Some(cloner);
        self
    }

    /// Adds the git setup that detects, installs and configures git on this device.
    #[must_use]
    pub fn with_git_setup(mut self, setup: Arc<dyn GitSetupPort>) -> Self {
        self.git_setup = Some(setup);
        self
    }

    pub(crate) fn git_setup(&self) -> AppResult<&dyn GitSetupPort> {
        self.git_setup.as_deref().ok_or_else(|| {
            AppError::Runtime("git setup is not available on this device".to_owned())
        })
    }

    pub(crate) fn cloner(&self) -> AppResult<&dyn RepoCloner> {
        self.cloner
            .as_deref()
            .ok_or_else(|| AppError::Runtime("cloning is not available on this device".to_owned()))
    }

    /// Roots with symlinks resolved: home first, then every existing `zones` folder.
    fn roots(&self, zones: &[PathBuf]) -> Vec<PathBuf> {
        std::iter::once(&self.home)
            .chain(zones)
            .filter_map(|root| root.canonicalize().ok())
            .collect()
    }

    /// Resolves `path` (existing or not) to a symlink-free path inside the roots.
    pub(crate) fn resolve(&self, path: &Path, zones: &[PathBuf]) -> AppResult<PathBuf> {
        if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(outside());
        }
        let mut tail = Vec::new();
        let mut base = path;
        let canonical = loop {
            if let Ok(found) = base.canonicalize() {
                break found;
            }
            let (Some(name), Some(parent)) = (base.file_name(), base.parent()) else {
                return Err(outside());
            };
            tail.push(name);
            base = parent;
        };
        let full = tail
            .iter()
            .rev()
            .fold(canonical, |acc, name| acc.join(name));
        if self.roots(zones).iter().any(|root| full.starts_with(root)) {
            Ok(full)
        } else {
            Err(outside())
        }
    }

    /// Creates the folder `name` in the existing folder `parent` and returns its path.
    /// Nothing that is already there is touched.
    pub(crate) fn create_dir(
        &self,
        parent: &Path,
        name: &str,
        zones: &[PathBuf],
    ) -> AppResult<PathBuf> {
        let name = folder_name(name)?;
        let parent = self.resolve(parent, zones)?;
        if !parent.is_dir() {
            return Err(AppError::Validation(
                "the folder to create it in does not exist".to_owned(),
            ));
        }
        let target = parent.join(name);
        // Creates this one level only and fails on anything already there, links included.
        std::fs::create_dir(&target).map_err(|err| {
            AppError::Validation(if err.kind() == ErrorKind::AlreadyExists {
                format!("a file or folder named \"{name}\" already exists here")
            } else {
                format!("cannot create the folder: {err}")
            })
        })?;
        Ok(target)
    }

    /// Sub-folders of `path` (the home folder when `None`), directories only.
    pub(crate) fn list(&self, path: Option<&Path>, zones: &[PathBuf]) -> AppResult<Listing> {
        let target = match path {
            Some(path) => self.resolve(path, zones)?,
            None => self.resolve(&self.home, zones)?,
        };
        let read = std::fs::read_dir(&target)
            .map_err(|err| AppError::Validation(format!("cannot open the folder: {err}")))?;
        let mut entries = Vec::new();
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            // `resolve` drops symlinks that leave the roots; plain files fail `is_dir`.
            let Ok(path) = self.resolve(&entry.path(), zones) else {
                continue;
            };
            if path.is_dir() {
                let is_git = path.join(".git").exists();
                entries.push(DirItem { name, path, is_git });
            }
        }
        entries.sort_by_key(|item| item.name.to_lowercase());
        let parent = target
            .parent()
            .and_then(|parent| self.resolve(parent, zones).ok());
        Ok(Listing {
            path: target,
            parent,
            entries,
        })
    }
}

/// `raw` trimmed, when it names one visible folder.
fn folder_name(raw: &str) -> AppResult<&str> {
    let name = raw.trim();
    let problem = if name.is_empty() {
        "enter a folder name"
    } else if name.starts_with('.') {
        "a folder name must not start with a dot"
    } else if name.contains(['/', '\\']) {
        "a folder name must not contain / or \\"
    } else if name.chars().any(char::is_control) {
        "a folder name must not contain control characters"
    } else if name.len() > NAME_MAX_BYTES {
        "that folder name is too long"
    } else {
        return Ok(name);
    };
    Err(AppError::Validation(problem.to_owned()))
}

fn outside() -> AppError {
    AppError::Validation("that folder is outside the folders this device allows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(home: &Path) -> DeviceFolders {
        DeviceFolders::new(home.to_path_buf())
    }

    #[test]
    fn lists_only_folders_and_marks_git() {
        let dir = tempfile::tempdir().expect("tmp");
        let home = dir.path().canonicalize().expect("home");
        std::fs::create_dir_all(home.join("repo/.git")).expect("repo");
        std::fs::create_dir(home.join("plain")).expect("plain");
        std::fs::create_dir(home.join(".hidden")).expect("hidden");
        std::fs::write(home.join("file.txt"), "secret").expect("file");
        let listing = folders(&home).list(None, &[]).expect("list");
        let names: Vec<_> = listing
            .entries
            .iter()
            .map(|e| (e.name.as_str(), e.is_git))
            .collect();
        assert_eq!(names, [("plain", false), ("repo", true)]);
    }

    #[test]
    fn refuses_parent_segments_and_outside_paths() {
        let dir = tempfile::tempdir().expect("tmp");
        let home = dir.path().join("home");
        std::fs::create_dir_all(home.join("a")).expect("a");
        let f = folders(&home);
        assert!(f.list(Some(&home.join("a/../..")), &[]).is_err());
        assert!(f.list(Some(dir.path()), &[]).is_err());
        assert!(f.list(Some(Path::new("relative")), &[]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_leaving_the_roots_are_refused_and_hidden() {
        let dir = tempfile::tempdir().expect("tmp");
        let home = dir.path().join("home");
        let other = dir.path().join("other");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&other).expect("other");
        std::os::unix::fs::symlink(&other, home.join("link")).expect("link");
        let f = folders(&home);
        assert!(f.list(Some(&home.join("link")), &[]).is_err());
        assert_eq!(f.list(None, &[]).expect("list").entries, []);
    }

    #[test]
    fn zones_extend_the_roots() {
        let dir = tempfile::tempdir().expect("tmp");
        let home = dir.path().join("home");
        let zone = dir.path().join("zone");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(zone.join("x")).expect("zone");
        let f = folders(&home);
        assert!(f.list(Some(&zone), &[]).is_err());
        assert_eq!(
            f.list(Some(&zone), std::slice::from_ref(&zone))
                .expect("zone")
                .entries
                .len(),
            1
        );
    }

    #[test]
    fn creates_one_folder_and_nothing_over_what_is_there() {
        let dir = tempfile::tempdir().expect("tmp");
        let home = dir.path().canonicalize().expect("home");
        std::fs::write(home.join("file"), "keep").expect("file");
        let f = folders(&home);

        let created = f.create_dir(&home, "  New app ", &[]).expect("create");

        assert_eq!(created, home.join("New app"));
        assert!(created.is_dir());
        for taken in ["New app", "file"] {
            let refused = f.create_dir(&home, taken, &[]).expect_err("taken");
            assert!(refused.to_string().contains("already exists"), "{refused}");
        }
        assert_eq!(
            std::fs::read_to_string(home.join("file")).expect("read"),
            "keep"
        );
        assert!(f.create_dir(&home.join("missing"), "x", &[]).is_err());
        assert!(!home.join("missing").exists());
        assert!(f.create_dir(&home.join("file"), "x", &[]).is_err());
    }

    #[test]
    fn refuses_names_that_are_not_one_visible_folder() {
        let dir = tempfile::tempdir().expect("tmp");
        let home = dir.path().join("home");
        std::fs::create_dir_all(home.join("a")).expect("a");
        let f = folders(&home);
        let long = "x".repeat(256);
        for name in [
            "", "   ", ".", "..", ".hidden", "a/b", "../up", "a\\b", "a\0b", "a\nb", &long,
        ] {
            assert!(f.create_dir(&home, name, &[]).is_err(), "{name:?}");
        }
        assert_eq!(f.list(Some(&home), &[]).expect("list").entries.len(), 1);
        f.create_dir(&home, &"x".repeat(255), &[]).expect("longest");
    }

    #[cfg(unix)]
    #[test]
    fn creates_nothing_outside_the_roots() {
        let dir = tempfile::tempdir().expect("tmp");
        let home = dir.path().join("home");
        let other = dir.path().join("other");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&other).expect("other");
        std::os::unix::fs::symlink(&other, home.join("link")).expect("link");
        std::os::unix::fs::symlink(other.join("gone"), home.join("broken")).expect("broken");
        let f = folders(&home);

        assert!(f.create_dir(&other, "x", &[]).is_err());
        assert!(f.create_dir(&home.join("link"), "x", &[]).is_err());
        assert!(f.create_dir(&home.join("broken"), "x", &[]).is_err());
        assert!(f.create_dir(&home, "broken", &[]).is_err());

        assert_eq!(std::fs::read_dir(&other).expect("read").count(), 0);
        f.create_dir(&other, "x", std::slice::from_ref(&other))
            .expect("a zone is a root");
    }
}
