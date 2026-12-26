//! Stages the release daemon into the app folder so `nsh package` ships it as an asset program.
//!
//! `app/nsh.json` lists `bundled` under `assets`; nsh signs what is in there before it signs the
//! app, and the app starts it as `asset:/bundled/kas` (`kas.exe` on Windows).

use super::pack::{fresh_dir, io_error};
use crate::run::Error;
use std::fs;
use std::path::Path;

/// Folder inside `app/` that holds the staged program; untracked.
pub(super) const STAGE_DIR: &str = "bundled";

/// File name of the daemon program for `triple`.
pub(super) fn program_name(triple: &str) -> &'static str {
    if triple.contains("windows") {
        "kas.exe"
    } else {
        "kas"
    }
}

/// Copies `binary` to `<app_dir>/bundled/<kas|kas.exe>`, runs `work`, then removes the folder again,
/// whether `work` succeeded or not.
pub(super) fn with_staged<T>(
    app_dir: &Path,
    binary: &Path,
    triple: &str,
    work: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    let stage = app_dir.join(STAGE_DIR);
    let _cleanup = RemoveOnDrop(&stage);
    fresh_dir(&stage)?;
    fs::copy(binary, stage.join(program_name(triple))).map_err(io_error)?;
    work()
}

struct RemoveOnDrop<'a>(&'a Path);

impl Drop for RemoveOnDrop<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::{STAGE_DIR, program_name, with_staged};
    use crate::run::Error;
    use std::fs;

    #[test]
    fn the_program_name_follows_the_target_os() {
        assert_eq!(program_name("aarch64-apple-darwin"), "kas");
        assert_eq!(program_name("x86_64-unknown-linux-gnu"), "kas");
        assert_eq!(program_name("x86_64-pc-windows-msvc"), "kas.exe");
    }

    fn setup() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().expect("temp dir");
        let binary = dir.path().join("built-kas");
        fs::write(&binary, b"daemon").expect("write binary");
        (dir, binary)
    }

    #[test]
    fn staging_puts_the_program_in_the_asset_folder_and_cleans_up() {
        for (triple, name) in [
            ("aarch64-apple-darwin", "kas"),
            ("x86_64-pc-windows-msvc", "kas.exe"),
        ] {
            let (dir, binary) = setup();
            let app = dir.path().join("app");
            fs::create_dir_all(&app).expect("app dir");
            let staged = app.join(STAGE_DIR).join(name);
            let seen =
                with_staged(&app, &binary, triple, || Ok(fs::read(&staged).ok())).expect("staged");
            assert_eq!(seen.as_deref(), Some(b"daemon".as_slice()), "{triple}");
            assert!(!app.join(STAGE_DIR).exists(), "{triple}: cleaned up");
        }
    }

    #[test]
    fn a_failing_step_still_removes_the_folder() {
        let (dir, binary) = setup();
        let app = dir.path().join("app");
        fs::create_dir_all(&app).expect("app dir");
        let result: Result<(), Error> = with_staged(&app, &binary, "aarch64-apple-darwin", || {
            Err(super::super::pack::fail("package failed"))
        });
        assert!(result.is_err());
        assert!(!app.join(STAGE_DIR).exists());
    }

    #[test]
    fn a_stale_folder_is_replaced() {
        let (dir, binary) = setup();
        let app = dir.path().join("app");
        fs::create_dir_all(app.join(STAGE_DIR)).expect("stale dir");
        fs::write(app.join(STAGE_DIR).join("old"), b"x").expect("stale file");
        let names = with_staged(&app, &binary, "aarch64-apple-darwin", || {
            Ok(fs::read_dir(app.join(STAGE_DIR))
                .expect("read")
                .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>())
        })
        .expect("staged");
        assert_eq!(names, ["kas"]);
    }
}
