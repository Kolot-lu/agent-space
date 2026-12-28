//! Finds the `claude-agent-acp` adapter that KAS downloaded itself.

use super::{BINARY_NAME, resolve_claude_acp_binary};
use kas_app::ADAPTER_ONLY_DIR;
use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::path::{Path, PathBuf};

/// File name of the adapter on this platform.
#[must_use]
pub fn adapter_file_name() -> String {
    format!("{BINARY_NAME}{EXE_SUFFIX}")
}

/// Looks for the adapter when an agent starts or a check runs, so a fresh download is
/// used without a restart.
#[derive(Debug, Clone)]
pub(crate) struct AdapterLookup {
    providers_root: Option<PathBuf>,
    users_own: fn() -> Option<PathBuf>,
}

impl Default for AdapterLookup {
    fn default() -> Self {
        Self {
            providers_root: None,
            users_own: resolve_claude_acp_binary,
        }
    }
}

impl AdapterLookup {
    /// Also looks under the folder KAS installs providers into.
    pub(crate) fn in_root(mut self, providers_root: PathBuf) -> Self {
        self.providers_root = Some(providers_root);
        self
    }

    /// Replaces the search for the user's own adapter.
    #[cfg(test)]
    pub(crate) fn users_own(mut self, find: fn() -> Option<PathBuf>) -> Self {
        self.users_own = find;
        self
    }

    /// Whether neither the user nor KAS has an adapter. `false` without a providers root,
    /// where there would be nowhere to download it to.
    pub(crate) fn lacks_adapter(&self) -> bool {
        self.providers_root
            .as_deref()
            .is_some_and(|root| (self.users_own)().is_none() && managed_adapter(root).is_none())
    }

    /// KAS's copy, when the user has no adapter of their own.
    pub(crate) fn kas_copy(&self) -> Option<PathBuf> {
        let root = self.providers_root.as_deref()?;
        if (self.users_own)().is_some() {
            return None;
        }
        managed_adapter(root)
    }
}

/// The adapter under `providers_root`: the newest copy downloaded on its own, otherwise
/// the newest one that came with an app install of Claude Code.
#[must_use]
pub fn managed_adapter(providers_root: &Path) -> Option<PathBuf> {
    [ADAPTER_ONLY_DIR, "claude"]
        .into_iter()
        .find_map(|dir| newest_copy(&providers_root.join(dir)))
}

fn newest_copy(versions: &Path) -> Option<PathBuf> {
    let file = adapter_file_name();
    fs::read_dir(versions)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Dot folders are downloads that did not finish.
            let adapter = entry.path().join(&file);
            (!name.starts_with('.') && adapter.is_file()).then_some((version_key(&name), adapter))
        })
        .max()
        .map(|(_, adapter)| adapter)
}

/// Orders `0.10.0` after `0.9.0`.
fn version_key(name: &str) -> Vec<u64> {
    name.trim_start_matches('v')
        .split(|c: char| !c.is_ascii_digit())
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, path: &str) -> PathBuf {
        let dir = root.join(path);
        fs::create_dir_all(&dir).expect("dirs");
        let file = dir.join(adapter_file_name());
        fs::write(&file, b"bin").expect("adapter");
        file
    }

    #[test]
    fn the_adapter_only_copy_wins_and_versions_compare_as_numbers() {
        let root = tempfile::tempdir().expect("temp");
        assert_eq!(managed_adapter(root.path()), None);

        let bundled = put(root.path(), "claude/2.1.0");
        put(root.path(), "claude-acp/.staging-9.0.0");
        assert_eq!(managed_adapter(root.path()), Some(bundled));

        put(root.path(), "claude-acp/0.9.0");
        let newest = put(root.path(), "claude-acp/0.10.0");
        assert_eq!(managed_adapter(root.path()), Some(newest));
    }

    #[test]
    fn the_users_own_adapter_wins_over_kas_copy() {
        let root = tempfile::tempdir().expect("temp");
        put(root.path(), "claude-acp/0.9.0");
        let lookup = AdapterLookup::default()
            .in_root(root.path().to_path_buf())
            .users_own(|| Some(PathBuf::from("claude-agent-acp")));

        assert_eq!(lookup.kas_copy(), None);
    }
}
