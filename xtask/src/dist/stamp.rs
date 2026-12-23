//! Builds the daemon with the release version: the binary reports `CARGO_PKG_VERSION`, which cargo
//! takes from the manifests, so the manifests carry the release version for the length of a build.

use super::pack::{fail, io_error};
use crate::run::Error;
use std::fs;
use std::path::{Path, PathBuf};

/// The workspace version as written in `[workspace.package]`.
pub(super) fn workspace_version(root_manifest: &str) -> Option<String> {
    let section = root_manifest.split("[workspace.package]").nth(1)?;
    section
        .lines()
        .take_while(|line| !line.trim_start().starts_with('['))
        .find_map(|line| {
            let value = line.strip_prefix("version = \"")?;
            Some(value.split('"').next()?.to_owned())
        })
}

/// `manifest` with every `version = "<from>"` (own version and path dependency requirements) set to `to`.
pub(super) fn restamp(manifest: &str, from: &str, to: &str) -> String {
    manifest.replace(
        &format!("version = \"{from}\""),
        &format!("version = \"{to}\""),
    )
}

/// Manifests rewritten to a release version; the original text comes back on drop.
pub(super) struct Stamped {
    originals: Vec<(PathBuf, String)>,
}

impl Stamped {
    /// Sets the workspace version to `version` in the root, crate and xtask manifests.
    /// Does nothing when it already matches.
    pub(super) fn apply(workspace: &Path, version: &str) -> Result<Self, Error> {
        let root = workspace.join("Cargo.toml");
        let root_text = fs::read_to_string(&root).map_err(io_error)?;
        let current = workspace_version(&root_text)
            .ok_or_else(|| fail("no version in [workspace.package] of the root Cargo.toml"))?;
        let mut stamped = Self {
            originals: Vec::new(),
        };
        if current == version {
            return Ok(stamped);
        }
        let mut manifests = vec![root, workspace.join("xtask").join("Cargo.toml")];
        for entry in fs::read_dir(workspace.join("crates")).map_err(io_error)? {
            let manifest = entry.map_err(io_error)?.path().join("Cargo.toml");
            if manifest.is_file() {
                manifests.push(manifest);
            }
        }
        // The lock file lists the member versions; cargo rewrites it for the new ones.
        manifests.push(workspace.join("Cargo.lock"));
        for path in manifests {
            let text = fs::read_to_string(&path).map_err(io_error)?;
            let is_lock = path.file_name().is_some_and(|name| name == "Cargo.lock");
            if !is_lock {
                fs::write(&path, restamp(&text, &current, version)).map_err(io_error)?;
            }
            stamped.originals.push((path, text));
        }
        Ok(stamped)
    }
}

impl Drop for Stamped {
    fn drop(&mut self) {
        for (path, text) in &self.originals {
            if fs::write(path, text).is_err() {
                eprintln!("could not restore {}", path.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{restamp, workspace_version};

    const ROOT: &str = "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace.dependencies]\nserde = { version = \"1.0.230\" }\n";

    #[test]
    fn reads_the_workspace_version() {
        assert_eq!(workspace_version(ROOT).as_deref(), Some("0.0.0"));
        assert_eq!(workspace_version("[workspace]\n"), None);
    }

    #[test]
    fn restamps_own_versions_only() {
        let dep = "kas-app = { path = \"../kas-app\", version = \"0.0.0\" }\nserde = { version = \"1.0.230\" }\n";
        assert_eq!(
            restamp(dep, "0.0.0", "1.2.3"),
            "kas-app = { path = \"../kas-app\", version = \"1.2.3\" }\nserde = { version = \"1.0.230\" }\n"
        );
        assert!(restamp(ROOT, "0.0.0", "1.2.3").contains("version = \"1.2.3\"\nedition"));
    }
}
