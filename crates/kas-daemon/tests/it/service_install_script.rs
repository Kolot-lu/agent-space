//! `scripts/install.sh` against a fake release on disk (`file://`), into a temp `HOME`.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TARGET: &str = "x86_64-unknown-linux-gnu";

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install.sh")
}

fn sha256(file: &Path) -> String {
    let (program, args): (&str, &[&str]) = if which("sha256sum") {
        ("sha256sum", &[])
    } else {
        ("shasum", &["-a", "256"])
    };
    let out = Command::new(program).args(args).arg(file).output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned()
}

fn which(program: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {program}")])
        .output()
        .is_ok_and(|out| out.status.success())
}

/// A release folder with one archive per `(version, target)` and a matching `SHA256SUMS`.
fn fake_release(root: &Path, assets: &[(&str, &str)]) -> PathBuf {
    let release = root.join("release");
    std::fs::create_dir_all(&release).unwrap();
    let mut sums = String::new();
    for (version, target) in assets {
        let stage = root.join(format!("stage-{version}-{target}"));
        std::fs::create_dir_all(&stage).unwrap();
        std::fs::write(
            stage.join("kas"),
            format!("#!/bin/sh\necho fake kas {version}\n"),
        )
        .unwrap();
        let name = format!("kas-{version}-{target}.tar.gz");
        let status = Command::new("tar")
            .arg("-czf")
            .arg(release.join(&name))
            .arg("-C")
            .arg(&stage)
            .arg("kas")
            .status()
            .unwrap();
        assert!(status.success());
        let _ = writeln!(sums, "{}  {name}", sha256(&release.join(&name)));
    }
    std::fs::write(release.join("SHA256SUMS"), sums).unwrap();
    release
}

fn install(root: &Path, release: &Path, arch: &str, extra: &[(&str, &str)]) -> Output {
    let mut command = Command::new("sh");
    command
        .arg(script())
        .env("HOME", root.join("home"))
        .env("KAS_INSTALL_OS", "Linux")
        .env("KAS_INSTALL_ARCH", arch)
        .env(
            "KAS_INSTALL_BASE_URL",
            format!("file://{}", release.display()),
        )
        .env("KAS_INSTALL_LIBC", "glibc 2.34")
        .env_remove("KAS_VERSION")
        .env_remove("KAS_INSTALL_DIR");
    for (key, value) in extra {
        command.env(key, value);
    }
    command.output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn installs_a_verified_binary_and_prints_the_next_step() {
    let dir = tempfile::tempdir().unwrap();
    let release = fake_release(dir.path(), &[("1.2.3", TARGET)]);
    let out = install(dir.path(), &release, "x86_64", &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let bin = dir.path().join("home/.local/bin/kas");
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(text(&run.stdout).trim(), "fake kas 1.2.3");
    let stdout = text(&out.stdout);
    assert!(stdout.contains("export PATH="), "PATH hint: {stdout}");
    assert!(stdout.contains("kas service install --iroh"), "{stdout}");
    assert!(stdout.contains("kas pair"), "{stdout}");
}

#[test]
fn wrong_checksum_fails_and_installs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let release = fake_release(dir.path(), &[("1.2.3", TARGET)]);
    let sums = release.join("SHA256SUMS");
    let line = std::fs::read_to_string(&sums).unwrap();
    std::fs::write(&sums, format!("{}{}", "0".repeat(64), &line[64..])).unwrap();
    let out = install(dir.path(), &release, "x86_64", &[]);
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains("checksum mismatch"),
        "{}",
        text(&out.stderr)
    );
    assert!(!dir.path().join("home/.local/bin/kas").exists());
}

#[test]
fn arm64_and_pinned_version_pick_the_right_archive() {
    let dir = tempfile::tempdir().unwrap();
    let release = fake_release(
        dir.path(),
        &[
            ("1.2.3", TARGET),
            ("1.2.3", "aarch64-unknown-linux-gnu"),
            ("1.2.30", "aarch64-unknown-linux-gnu"),
        ],
    );
    let out = install(
        dir.path(),
        &release,
        "aarch64",
        &[("KAS_VERSION", "v1.2.3")],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let run = Command::new(dir.path().join("home/.local/bin/kas"))
        .output()
        .unwrap();
    assert_eq!(text(&run.stdout).trim(), "fake kas 1.2.3");
}

#[test]
fn app_package_listed_first_is_never_taken_for_the_daemon() {
    let dir = tempfile::tempdir().unwrap();
    let release = fake_release(dir.path(), &[("1.2.3", TARGET)]);
    let sums = release.join("SHA256SUMS");
    let daemon_line = std::fs::read_to_string(&sums).unwrap();
    let app_line = format!("{}  kas-app-1.2.3-{TARGET}.tar.gz\n", "a".repeat(64));
    std::fs::write(&sums, format!("{app_line}{daemon_line}")).unwrap();
    let out = install(dir.path(), &release, "x86_64", &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let run = Command::new(dir.path().join("home/.local/bin/kas"))
        .output()
        .unwrap();
    assert_eq!(text(&run.stdout).trim(), "fake kas 1.2.3");
}

#[test]
fn a_too_old_linux_is_refused_and_the_installed_binary_stays() {
    let dir = tempfile::tempdir().unwrap();
    let release = fake_release(dir.path(), &[("1.2.3", TARGET)]);
    let bin = dir.path().join("home/.local/bin/kas");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    std::fs::write(&bin, "old").unwrap();
    for libc in ["glibc 2.33", "glibc 2.31", "glibc 2.9", "musl"] {
        let out = install(
            dir.path(),
            &release,
            "x86_64",
            &[("KAS_INSTALL_LIBC", libc)],
        );
        assert!(!out.status.success(), "{libc}");
        let err = text(&out.stderr);
        assert!(err.contains("glibc 2.34 or newer"), "{err}");
        assert_eq!(std::fs::read_to_string(&bin).unwrap(), "old", "{libc}");
    }
    for libc in ["glibc 2.34", "glibc 2.40", "glibc 3.0"] {
        let out = install(
            dir.path(),
            &release,
            "x86_64",
            &[("KAS_INSTALL_LIBC", libc)],
        );
        assert!(out.status.success(), "{libc}: {}", text(&out.stderr));
    }
}

#[test]
fn unsupported_system_is_refused_clearly() {
    let dir = tempfile::tempdir().unwrap();
    let release = fake_release(dir.path(), &[("1.2.3", TARGET)]);
    let out = install(dir.path(), &release, "riscv64", &[]);
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains("unsupported system"),
        "{}",
        text(&out.stderr)
    );
}
