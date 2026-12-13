//! Build daemon binaries and launch the nsh desktop app.

use crate::args::default_jobs;
use crate::run::{
    self, Error, cargo_with_jobs, run_command, run_command_status, tool_is_available,
};
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};

/// Build `kas` and `fake-acp-agent`, then start the app with those binaries on `PATH`.
pub(crate) fn run_app(release: bool) -> Result<ExitCode, Error> {
    if !tool_is_available("nsh") {
        return Err(Error::MissingTool {
            tool: "nsh".to_owned(),
            install: run::install_hint("nsh"),
        });
    }
    let host = nsh_host_target()?;
    let workspace = workspace_dir();
    let jobs = default_jobs();
    let mut build = cargo_with_jobs(
        ["build", "-p", "kas-daemon", "-p", "kas-providers", "--bins"],
        jobs,
    );
    if release {
        build.arg("--release");
    }
    build.current_dir(&workspace);
    run_command("build", build)?;
    let mut app = Command::new("nsh");
    app.args(["run", ".", "--target", host]);
    app.current_dir(workspace.join("app"));
    app.env("PATH", prefixed_path(&artifact_dir(&workspace, release))?);
    let status = run_command_status("nsh", app)?;
    Ok(exit_code_from_status(status))
}

fn nsh_host_target() -> Result<&'static str, Error> {
    match env::consts::OS {
        "macos" => Ok("macos"),
        "linux" => Ok("linux"),
        "windows" => Ok("windows"),
        other => Err(Error::UnsupportedOs {
            os: other.to_owned(),
        }),
    }
}

fn workspace_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn artifact_dir(workspace: &Path, release: bool) -> PathBuf {
    let profile = if release { "release" } else { "debug" };
    match env::var_os("CARGO_TARGET_DIR") {
        Some(dir) => PathBuf::from(dir).join(profile),
        None => workspace.join("target").join(profile),
    }
}

fn prefixed_path(bin_dir: &Path) -> Result<OsString, Error> {
    let mut dirs = vec![bin_dir.to_path_buf()];
    if let Some(inherited) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&inherited));
    }
    env::join_paths(dirs).map_err(|err| Error::InProcess {
        step: "run".to_owned(),
        message: format!("could not build PATH: {err}"),
    })
}

fn exit_code_from_status(status: ExitStatus) -> ExitCode {
    status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .map_or(ExitCode::FAILURE, ExitCode::from)
}

#[cfg(test)]
mod tests {
    use super::nsh_host_target;

    #[test]
    fn nsh_host_target_matches_known_oses() {
        let os = std::env::consts::OS;
        match os {
            "macos" | "linux" | "windows" => {
                assert_eq!(nsh_host_target().expect("host"), os);
            }
            other => {
                let err = nsh_host_target().expect_err("unsupported");
                let message = err.to_string();
                assert!(message.contains(other), "{message}");
            }
        }
    }
}
