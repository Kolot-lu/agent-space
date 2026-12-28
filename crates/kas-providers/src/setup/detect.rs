//! Finds provider CLIs on PATH, under the home directory and in the desktop bundle.

use crate::profiles::setup_spec_for;
use kas_app::BinarySource;
use kas_domain::ProviderId;
use std::fs;
use std::path::{Path, PathBuf};

/// Directories searched for an existing provider install.
#[derive(Debug, Clone)]
pub struct SearchRoots {
    home: PathBuf,
    path_dirs: Vec<PathBuf>,
    extra_bins: Vec<PathBuf>,
}

impl SearchRoots {
    /// Roots for tests and callers that already know the directories to search.
    #[must_use]
    pub fn new(home: PathBuf, path_dirs: Vec<PathBuf>) -> Self {
        Self {
            home,
            path_dirs,
            extra_bins: Vec::new(),
        }
    }

    /// Roots from the current process: home, `PATH`, and the usual Homebrew prefixes.
    #[must_use]
    pub fn host() -> Self {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map_or_else(|| PathBuf::from("."), PathBuf::from);
        let path_dirs = std::env::var_os("PATH")
            .map_or_default(|value| std::env::split_paths(&value).collect());
        let extra_bins = ["/opt/homebrew/bin", "/usr/local/bin"]
            .into_iter()
            .map(PathBuf::from)
            .filter(|path| path.is_dir())
            .collect();
        Self {
            home,
            path_dirs,
            extra_bins,
        }
    }

    /// Drops the `PATH` directories that `own` names.
    pub(crate) fn leave_out(&mut self, own: impl Fn(&Path) -> bool) {
        self.path_dirs.retain(|dir| !own(dir));
    }

    /// Whether `program` is an installed CLI under these roots: a bare name (searched on
    /// `PATH`), a file in a searched directory, or a desktop bundle.
    pub(crate) fn holds(&self, program: &Path) -> bool {
        let Some(dir) = program.parent().filter(|dir| !dir.as_os_str().is_empty()) else {
            return true;
        };
        let local_bin = self.home.join(".local").join("bin");
        let searched = self.path_dirs.iter().chain(&self.extra_bins);
        searched
            .chain([&local_bin])
            .any(|candidate| candidate == dir)
            || program.starts_with(self.home.join("Library").join("Application Support"))
    }
}

/// Install candidates for `provider`, user installs before a desktop bundle.
#[must_use]
pub(super) fn detect_installs(
    provider: &ProviderId,
    roots: &SearchRoots,
) -> Vec<(PathBuf, BinarySource)> {
    let Some(spec) = setup_spec_for(provider.as_str()) else {
        return Vec::new();
    };
    detect_named(roots, spec.detect_cli, spec.detect_desktop_bundle)
}

/// The CLI of `provider` under `roots`, as a session would find it.
#[must_use]
pub fn find_provider_cli(provider: &ProviderId, roots: &SearchRoots) -> Option<PathBuf> {
    preferred_install(provider, roots).map(|(path, _)| path)
}

/// First candidate, if any. Native CLI is preferred over a desktop bundle.
#[must_use]
pub(crate) fn preferred_install(
    provider: &ProviderId,
    roots: &SearchRoots,
) -> Option<(PathBuf, BinarySource)> {
    detect_installs(provider, roots).into_iter().next()
}

fn detect_named(
    roots: &SearchRoots,
    name: &str,
    include_desktop: bool,
) -> Vec<(PathBuf, BinarySource)> {
    let mut found = Vec::new();
    for dir in roots.path_dirs.iter().chain(roots.extra_bins.iter()) {
        push_named(&mut found, dir, name, BinarySource::UserInstall);
    }
    push_named(
        &mut found,
        &roots.home.join(".local").join("bin"),
        name,
        BinarySource::UserInstall,
    );
    if include_desktop {
        push_desktop_bundle(&mut found, &roots.home);
    }
    found
}

fn push_named(
    found: &mut Vec<(PathBuf, BinarySource)>,
    dir: &Path,
    name: &str,
    source: BinarySource,
) {
    push_file(found, dir.join(name), source);
    if cfg!(windows) {
        push_file(found, dir.join(format!("{name}.exe")), source);
    }
}

fn push_desktop_bundle(found: &mut Vec<(PathBuf, BinarySource)>, home: &Path) {
    let versions = home
        .join("Library")
        .join("Application Support")
        .join("Claude")
        .join("claude-code");
    let Ok(entries) = fs::read_dir(&versions) else {
        return;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let binary = entry
            .path()
            .join("claude.app")
            .join("Contents")
            .join("MacOS")
            .join("claude");
        push_file(found, binary, BinarySource::DesktopBundle);
    }
}

fn push_file(found: &mut Vec<(PathBuf, BinarySource)>, path: PathBuf, source: BinarySource) {
    if !path.is_file() {
        return;
    }
    if found.iter().any(|(existing, _)| existing == &path) {
        return;
    }
    found.push((path, source));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_installed_clis_and_nothing_else() {
        let roots = SearchRoots::new(PathBuf::from("/home/u"), vec![PathBuf::from("/usr/bin")]);
        for installed in [
            "cursor-agent",
            "/usr/bin/opencode",
            "/home/u/.local/bin/cursor-agent",
            "/home/u/Library/Application Support/Claude/claude-code/2/claude",
        ] {
            assert!(roots.holds(Path::new(installed)), "{installed}");
        }
        for own in [
            "/tmp/stub/cursor-agent",
            "/home/u/project/target/debug/fake-acp-agent",
        ] {
            assert!(!roots.holds(Path::new(own)), "{own}");
        }
    }

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("dir");
        }
        fs::write(path, b"bin").expect("file");
    }

    #[test]
    fn finds_path_local_bin_and_desktop_bundle() {
        let root = tempfile::tempdir().expect("temp");
        let home = root.path().join("home");
        let path_dir = root.path().join("path");
        touch(&path_dir.join("claude"));
        touch(&home.join(".local").join("bin").join("claude"));
        touch(
            &home
                .join("Library")
                .join("Application Support")
                .join("Claude")
                .join("claude-code")
                .join("2.0.0")
                .join("claude.app")
                .join("Contents")
                .join("MacOS")
                .join("claude"),
        );
        let roots = SearchRoots::new(home.clone(), vec![path_dir.clone()]);
        let claude = ProviderId::new("claude").expect("id");
        let found = detect_installs(&claude, &roots);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].1, BinarySource::UserInstall);
        assert_eq!(found[0].0, path_dir.join("claude"));
        assert_eq!(found[1].0, home.join(".local").join("bin").join("claude"));
        assert_eq!(found[2].1, BinarySource::DesktopBundle);
        assert_eq!(
            preferred_install(&claude, &roots).map(|(_, source)| source),
            Some(BinarySource::UserInstall)
        );
    }

    #[test]
    fn cursor_ignores_bare_agent_and_has_no_desktop_bundle() {
        let root = tempfile::tempdir().expect("temp");
        let path_dir = root.path().join("path");
        touch(&path_dir.join("agent"));
        touch(&path_dir.join("cursor-agent"));
        let roots = SearchRoots::new(root.path().join("home"), vec![path_dir.clone()]);
        let cursor = ProviderId::new("cursor").expect("id");
        let found = detect_installs(&cursor, &roots);
        assert_eq!(
            found,
            vec![(path_dir.join("cursor-agent"), BinarySource::UserInstall)]
        );
    }

    #[test]
    fn opencode_detects_cli_from_setup_data() {
        let root = tempfile::tempdir().expect("temp");
        let path_dir = root.path().join("path");
        touch(&path_dir.join("opencode"));
        let roots = SearchRoots::new(root.path().join("home"), vec![path_dir.clone()]);
        let opencode = ProviderId::new("opencode").expect("id");
        let found = detect_installs(&opencode, &roots);
        assert_eq!(
            found,
            vec![(path_dir.join("opencode"), BinarySource::UserInstall)]
        );
    }

    #[test]
    fn dedupes_a_path_dir_that_is_also_local_bin() {
        let root = tempfile::tempdir().expect("temp");
        let home = root.path().join("home");
        let local_bin = home.join(".local").join("bin");
        touch(&local_bin.join("claude"));
        let roots = SearchRoots::new(home, vec![local_bin]);
        let claude = ProviderId::new("claude").expect("id");
        assert_eq!(detect_installs(&claude, &roots).len(), 1);
    }
}
