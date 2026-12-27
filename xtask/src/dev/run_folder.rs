//! Where `cargo xtask run` starts the daemon binaries from: a copy of its own, so a later build
//! does not change the file a running KAS was started from.

use crate::run::Error;
use std::env::consts::EXE_SUFFIX;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

const BINARIES: [&str; 2] = ["kas", "fake-acp-agent"];

/// `<target>/run/<profile>`; an isolated instance has `run-isolated` of its own.
pub(super) fn run_folder(target: &Path, profile: &str, isolated: bool) -> PathBuf {
    let mode = if isolated { "run-isolated" } else { "run" };
    target.join(mode).join(profile)
}

/// Copies the built binaries from `built` into `folder`, replacing what is there.
pub(super) fn stage(built: &Path, folder: &Path) -> Result<(), Error> {
    fs::create_dir_all(folder).map_err(|err| failed("create", folder, &err))?;
    for name in BINARIES {
        let file = format!("{name}{EXE_SUFFIX}");
        replace(&built.join(&file), &folder.join(&file))?;
    }
    Ok(())
}

/// Copies to a temporary file and renames it over `to`: a running `to` is never written into.
fn replace(from: &Path, to: &Path) -> Result<(), Error> {
    let temp = to.with_extension(format!("tmp-{}", std::process::id()));
    let result = copy_keeping_time(from, &temp)
        .map_err(|err| failed("copy", from, &err))
        .and_then(|()| {
            fs::rename(&temp, to).map_err(|err| {
                let mut error = failed("replace", to, &err);
                if cfg!(windows)
                    && let Error::InProcess { message, .. } = &mut error
                {
                    message.push_str(
                        "; Windows cannot replace a running program: quit the app and daemon \
                         started from this folder, then run again",
                    );
                }
                error
            })
        });
    if result.is_err() {
        // Best effort: the failure above is the one to report.
        let _ = fs::remove_file(&temp);
    }
    result
}

/// A copy with the source's permissions and modification time: the daemon's build id is made of
/// that time and the size, so an unchanged binary must keep both.
fn copy_keeping_time(from: &Path, to: &Path) -> io::Result<()> {
    match fs::remove_file(to) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    // A new file, never a hard link; APFS makes it a clone, which keeps the code signature.
    fs::copy(from, to)?;
    let modified = fs::metadata(from)?.modified()?;
    File::options().write(true).open(to)?.set_modified(modified)
}

fn failed(action: &str, path: &Path, err: &io::Error) -> Error {
    Error::InProcess {
        step: "run".to_owned(),
        message: format!("could not {action} {}: {err}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::{BINARIES, run_folder, stage};
    use std::env::consts::EXE_SUFFIX;
    use std::fs;
    use std::path::Path;

    #[test]
    fn each_mode_and_profile_has_its_own_folder() {
        let target = Path::new("/work/target");
        for (profile, isolated, expected) in [
            ("debug", false, "run/debug"),
            ("release", false, "run/release"),
            ("debug", true, "run-isolated/debug"),
            ("release", true, "run-isolated/release"),
        ] {
            assert_eq!(run_folder(target, profile, isolated), target.join(expected));
        }
    }

    fn build(dir: &Path, content: &str) {
        fs::create_dir_all(dir).expect("dir");
        for name in BINARIES {
            fs::write(dir.join(format!("{name}{EXE_SUFFIX}")), content).expect("write");
        }
    }

    #[test]
    fn staging_keeps_the_modification_time_and_leaves_no_temporary_file() {
        let root = tempfile::tempdir().expect("tempdir");
        let (built, folder) = (root.path().join("built"), root.path().join("run"));
        build(&built, "one");
        stage(&built, &folder).expect("stage");
        for name in BINARIES {
            let file = format!("{name}{EXE_SUFFIX}");
            let modified = |dir: &Path| fs::metadata(dir.join(&file)).and_then(|m| m.modified());
            assert_eq!(
                modified(&folder).expect("copy"),
                modified(&built).expect("source")
            );
        }
        assert_eq!(fs::read_dir(&folder).expect("read").count(), BINARIES.len());
    }

    #[cfg(unix)]
    #[test]
    fn replacing_leaves_the_old_open_file_untouched() {
        use std::io::Read;
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().expect("tempdir");
        let (built, folder) = (root.path().join("built"), root.path().join("run"));
        build(&built, "one");
        stage(&built, &folder).expect("first");
        let mut running = fs::File::open(folder.join("kas")).expect("open");
        build(&built, "two");
        fs::set_permissions(built.join("kas"), fs::Permissions::from_mode(0o755)).expect("mode");
        stage(&built, &folder).expect("second");

        let mut old = String::new();
        running.read_to_string(&mut old).expect("read old");
        assert_eq!(old, "one");
        assert_eq!(fs::read_to_string(folder.join("kas")).expect("new"), "two");
        let mode = fs::metadata(folder.join("kas"))
            .expect("meta")
            .permissions();
        assert_eq!(mode.mode() & 0o111, 0o111);
    }

    #[test]
    fn a_missing_binary_is_reported_by_path() {
        let root = tempfile::tempdir().expect("tempdir");
        let error =
            stage(&root.path().join("built"), &root.path().join("run")).expect_err("nothing built");
        assert!(error.to_string().contains("kas"), "{error}");
    }
}
