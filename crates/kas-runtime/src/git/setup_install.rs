//! Installing git per operating system.

use kas_app::ports::GitInstall;
use kas_app::{AppError, AppResult};
use std::process::Stdio;
use tokio::process::Command;

/// Operating systems with a different install route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    pub(super) const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// Text of `/etc/os-release` (empty when unreadable or not Linux).
pub(super) fn read_os_release() -> String {
    std::fs::read_to_string("/etc/os-release").unwrap_or_default()
}

/// The install route shown to the user.
pub(super) fn route(os: Os, os_release: &str) -> GitInstall {
    match os {
        Os::Mac => GitInstall::Installer,
        Os::Windows => GitInstall::Winget,
        Os::Linux => GitInstall::Command(linux_command(os_release)),
    }
}

/// Program and arguments that install git, when the app runs one itself.
fn installer_command(os: Os) -> Option<(&'static str, &'static [&'static str])> {
    match os {
        Os::Mac => Some(("xcode-select", &["--install"])),
        Os::Windows => Some((
            "winget",
            &[
                "install",
                "--id",
                "Git.Git",
                "-e",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ],
        )),
        Os::Linux => None,
    }
}

/// macOS opens Apple's installer and returns at once; Windows waits for winget; Linux does nothing.
pub(super) async fn run_installer(os: Os) -> AppResult<()> {
    let Some((program, args)) = installer_command(os) else {
        return Ok(());
    };
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|err| AppError::Runtime(format!("could not start {program}: {err}")))?;
    // `xcode-select --install` exits non-zero when the tools are already there or an
    // installer window is already open; the card reads the real state afterwards.
    if output.status.success() || os == Os::Mac {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let text = if text.trim().is_empty() {
        String::from_utf8_lossy(&output.stderr)
    } else {
        text
    };
    Err(AppError::Runtime(format!(
        "{program} could not install git: {}",
        text.trim()
    )))
}

fn linux_command(os_release: &str) -> String {
    let ids = distro_ids(os_release);
    let has = |names: &[&str]| ids.iter().any(|id| names.contains(&id.as_str()));
    if has(&["debian", "ubuntu"]) {
        "sudo apt install git"
    } else if has(&["fedora", "rhel", "centos"]) {
        "sudo dnf install git"
    } else if has(&["arch"]) {
        "sudo pacman -S git"
    } else {
        "Install git with your package manager, then press Check again"
    }
    .to_owned()
}

/// `ID` and the words of `ID_LIKE` from os-release text.
fn distro_ids(os_release: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for line in os_release.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key == "ID" || key == "ID_LIKE" {
            ids.extend(
                value
                    .trim_matches('"')
                    .split_whitespace()
                    .map(str::to_lowercase),
            );
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(text: &str) -> String {
        match route(Os::Linux, text) {
            GitInstall::Command(text) => text,
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn linux_command_follows_the_distro() {
        assert_eq!(
            command("ID=ubuntu\nID_LIKE=debian\n"),
            "sudo apt install git"
        );
        assert_eq!(command("ID=\"fedora\"\n"), "sudo dnf install git");
        assert_eq!(
            command("ID=rocky\nID_LIKE=\"rhel centos fedora\"\n"),
            "sudo dnf install git"
        );
        assert_eq!(command("ID=arch\n"), "sudo pacman -S git");
        assert_eq!(command("ID=manjaro\nID_LIKE=arch\n"), "sudo pacman -S git");
        assert!(command("").starts_with("Install git with your package manager"));
        assert!(command("ID=nixos\n").starts_with("Install git with your package manager"));
    }

    #[test]
    fn routes_and_installer_commands_per_os() {
        assert_eq!(route(Os::Mac, ""), GitInstall::Installer);
        assert_eq!(route(Os::Windows, ""), GitInstall::Winget);
        assert_eq!(
            installer_command(Os::Mac),
            Some(("xcode-select", &["--install"][..]))
        );
        let (program, args) = installer_command(Os::Windows).unwrap();
        assert_eq!(program, "winget");
        assert!(args.starts_with(&["install", "--id", "Git.Git", "-e", "--silent"]));
        assert_eq!(installer_command(Os::Linux), None);
    }
}
