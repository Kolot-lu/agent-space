//! Detects a daemon that ships inside the desktop app package.
//!
//! The package keeps programs at `<root>/nsh/assets/bundled/<exe>` with `<root>/nsh/bundle.nshc`
//! beside `assets/`. Swapping such a file would break the app's code seal, and the next app update
//! replaces it anyway, so the daemon never updates itself there.

use std::ffi::OsStr;
use std::path::Path;

/// Why a bundled daemon does not update itself.
pub(super) const BUNDLED_REASON: &str =
    "This daemon ships inside the app; it updates together with the app.";

const MARKER: &str = "bundle.nshc";

/// True when `exe` lies in `…/nsh/assets/bundled/` of an app package; `exists` tells whether a
/// path is there (the real file system in production).
pub(super) fn is_bundled(exe: &Path, exists: impl Fn(&Path) -> bool) -> bool {
    let bundled = exe.parent();
    let assets = bundled.and_then(Path::parent);
    let nsh = assets.and_then(Path::parent);
    named(bundled, "bundled")
        && named(assets, "assets")
        && named(nsh, "nsh")
        && nsh.is_some_and(|dir| exists(&dir.join(MARKER)))
}

fn named(path: Option<&Path>, expected: &str) -> bool {
    path.and_then(Path::file_name) == Some(OsStr::new(expected))
}

#[cfg(test)]
mod tests {
    use super::is_bundled;
    use std::path::{Path, PathBuf};

    fn with_marker(marker: &'static str) -> impl Fn(&Path) -> bool {
        move |path| path.ends_with(marker)
    }

    #[test]
    fn app_package_layouts_are_bundled() {
        let marker = with_marker("nsh/bundle.nshc");
        for exe in [
            "/Applications/App.app/Contents/Resources/nsh/assets/bundled/kas",
            "/opt/App/nsh/assets/bundled/kas",
        ] {
            assert!(is_bundled(Path::new(exe), &marker), "{exe}");
        }
        let windows: PathBuf = ["C:", "App", "nsh", "assets", "bundled", "kas.exe"]
            .iter()
            .collect();
        assert!(is_bundled(&windows, with_marker("bundle.nshc")));
    }

    #[test]
    fn near_misses_are_not_bundled() {
        let marker = with_marker("bundle.nshc");
        for exe in [
            "/home/u/.local/bin/kas",
            "/opt/App/nsh/assets/other/kas",
            "/opt/App/nsh/resources/bundled/kas",
            "/opt/App/app/assets/bundled/kas",
            "/assets/bundled/kas",
            "kas",
        ] {
            assert!(!is_bundled(Path::new(exe), &marker), "{exe}");
        }
    }

    #[test]
    fn the_package_marker_must_be_beside_assets() {
        let exe = Path::new("/opt/App/nsh/assets/bundled/kas");
        assert!(!is_bundled(exe, |_| false));
        assert!(!is_bundled(exe, with_marker("assets/bundle.nshc")));
    }
}
