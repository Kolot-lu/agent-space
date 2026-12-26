//! Folder access for choosing project folders on this device: browsing and cloning stay inside
//! the daemon user's home folder and the project storage zones.

use kas_app::ports::{GitSetupPort, RepoCloner};
use kas_app::{AppError, AppResult};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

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
}
