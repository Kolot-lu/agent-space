//! Where Chrome, Chromium or Edge may be installed, per operating system.

use std::path::{Path, PathBuf};

/// The operating system families with their own install locations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Platform {
    /// `.app` bundles under `/Applications` and `~/Applications`.
    MacOs,
    /// Binaries on `PATH`, plus the snap location.
    Linux,
    /// `Program Files` and `LocalAppData` folders.
    Windows,
}

impl Platform {
    /// The platform this binary runs on.
    pub(crate) fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// The environment the candidate list is built from.
#[derive(Debug, Clone, Default)]
pub(crate) struct Env {
    /// The user's home folder.
    pub home: Option<PathBuf>,
    /// The folders of `PATH`.
    pub path_dirs: Vec<PathBuf>,
    /// `%ProgramFiles%`, `%ProgramFiles(x86)%` and `%LocalAppData%`.
    pub windows_roots: Vec<PathBuf>,
}

impl Env {
    /// Reads the real process environment.
    pub(crate) fn from_process() -> Self {
        let path_dirs = std::env::var_os("PATH")
            .map_or_else(Vec::new, |raw| std::env::split_paths(&raw).collect());
        let windows_roots = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"]
            .iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .collect();
        Self {
            home: std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from),
            path_dirs,
            windows_roots,
        }
    }
}

const MAC_APPS: [&str; 4] = [
    "Google Chrome",
    "Chromium",
    "Microsoft Edge",
    "Brave Browser",
];
const LINUX_NAMES: [&str; 5] = [
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
];
const SNAP_CHROMIUM: &str = "/snap/bin/chromium";
const WINDOWS_BROWSERS: [[&str; 4]; 2] = [
    ["Google", "Chrome", "Application", "chrome.exe"],
    ["Microsoft", "Edge", "Application", "msedge.exe"],
];

/// Every place a browser may be, most preferred first.
pub(crate) fn candidates(platform: Platform, env: &Env) -> Vec<PathBuf> {
    match platform {
        Platform::MacOs => mac(env),
        Platform::Linux => linux(env),
        Platform::Windows => windows(env),
    }
}

fn mac(env: &Env) -> Vec<PathBuf> {
    let mut folders = vec![PathBuf::from("/Applications")];
    folders.extend(env.home.iter().map(|home| home.join("Applications")));
    let mut found = Vec::new();
    for app in MAC_APPS {
        for folder in &folders {
            found.push(
                folder
                    .join(format!("{app}.app"))
                    .join("Contents")
                    .join("MacOS")
                    .join(app),
            );
        }
    }
    found
}

fn linux(env: &Env) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = LINUX_NAMES
        .iter()
        .flat_map(|name| env.path_dirs.iter().map(move |dir| dir.join(name)))
        .collect();
    found.push(PathBuf::from(SNAP_CHROMIUM));
    found
}

fn windows(env: &Env) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for parts in WINDOWS_BROWSERS {
        for root in &env.windows_roots {
            found.push(
                parts
                    .iter()
                    .fold(root.clone(), |path, part| path.join(part)),
            );
        }
    }
    found
}

/// The browser to use: `override_path` when `exists` says it is there, else the first existing
/// candidate.
pub(crate) fn find(
    override_path: Option<&str>,
    candidates: &[PathBuf],
    exists: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let chosen = override_path
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .map(PathBuf::from)
        .filter(|path| exists(path));
    chosen.or_else(|| candidates.iter().find(|path| exists(path)).cloned())
}
