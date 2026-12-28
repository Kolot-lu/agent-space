//! `kas service` with a recording command runner: nothing touches the real service manager.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use clap::Parser;
use kas_daemon::{Cli, Commands, ServiceContext, run_service_io};
use kas_runtime::RuntimeError;
use kas_runtime::service::{Cmd, CommandExec, ExecOutput, ServiceEnv, ServiceKind};
use std::cell::RefCell;
use std::path::Path;

struct Recorder {
    calls: RefCell<Vec<String>>,
    stdout: &'static str,
}

impl CommandExec for Recorder {
    fn run(&self, cmd: &Cmd) -> Result<ExecOutput, RuntimeError> {
        self.calls.borrow_mut().push(cmd.display());
        Ok(ExecOutput {
            success: true,
            stdout: self.stdout.to_owned(),
            stderr: String::new(),
        })
    }
}

fn setup() -> (tempfile::TempDir, Recorder) {
    (tempfile::tempdir().unwrap(), recorder(""))
}

fn recorder(stdout: &'static str) -> Recorder {
    Recorder {
        calls: RefCell::new(Vec::new()),
        stdout,
    }
}

fn context<'a>(
    kind: ServiceKind,
    exec: &'a Recorder,
    root: &Path,
    env_token: Option<&str>,
) -> ServiceContext<'a> {
    ServiceContext {
        kind,
        exec,
        env: ServiceEnv {
            home: root.join("home"),
            config_home: root.join("home/.config"),
            user: "deploy".into(),
            uid: Some(501),
        },
        exe: "/usr/local/bin/kas".into(),
        default_data_dir: root.join("data"),
        path: Some("/opt/bin:/usr/bin".to_owned()),
        env_token: env_token.map(str::to_owned),
    }
}

fn run(line: &str, ctx: &ServiceContext<'_>) -> (u8, String, String) {
    let words: Vec<&str> = std::iter::once("kas")
        .chain(line.split_whitespace())
        .collect();
    let Commands::Service(args) = Cli::try_parse_from(words).expect("parse").command else {
        panic!("not a service command");
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_service_io(args, ctx, &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// Runs one command line against a fresh temp home.
fn run_fresh(kind: ServiceKind, line: &str, stdout: &'static str) -> (u8, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let exec = recorder(stdout);
    run(line, &context(kind, &exec, dir.path(), None))
}

#[test]
fn dry_run_prints_each_os_format_and_runs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    for (kind, marker, command) in [
        (
            ServiceKind::Launchd,
            "<key>RunAtLoad</key>",
            "$ launchctl bootstrap gui/501",
        ),
        (
            ServiceKind::SystemdUser,
            "WantedBy=default.target",
            "$ systemctl --user enable --now kas.service",
        ),
        (
            ServiceKind::SystemdSystem,
            "User=deploy",
            "$ systemctl enable --now kas.service",
        ),
        (
            ServiceKind::TaskScheduler,
            "<LogonTrigger>",
            "$ schtasks /Create /XML",
        ),
    ] {
        let exec = recorder("");
        let ctx = context(kind, &exec, dir.path(), None);
        let (code, out, err) = run("service install --dry-run", &ctx);
        assert_eq!(code, 0, "{kind:?}: {err}");
        assert!(out.contains(marker), "{kind:?}: {out}");
        assert!(out.contains(command), "{kind:?}: {out}");
        assert!(
            exec.calls.borrow().is_empty(),
            "{kind:?} ran {:?}",
            exec.calls
        );
    }
    assert!(!dir.path().join("home").exists(), "dry run wrote files");
}

#[test]
fn a_system_service_as_root_needs_allow_root() {
    let (dir, exec) = setup();
    let mut ctx = context(ServiceKind::SystemdSystem, &exec, dir.path(), None);
    ctx.env.user = "root".into();
    for line in [
        "service install --system",
        "service install --system --dry-run",
    ] {
        let (code, out, err) = run(line, &ctx);
        assert_eq!((code, out.as_str()), (2, ""), "{line}");
        assert!(
            err.contains("as root") && err.contains("--allow-root"),
            "{err}"
        );
    }
    assert!(exec.calls.borrow().is_empty());
    let (code, out, err) = run("service install --system --dry-run --allow-root", &ctx);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("User=root"), "{out}");

    // A user unit of a root login is what that person asked for.
    let mut ctx = context(ServiceKind::SystemdUser, &exec, dir.path(), None);
    ctx.env.user = "root".into();
    assert_eq!(run("service install --dry-run", &ctx).0, 0);
}

#[test]
fn serve_flags_are_carried_into_the_unit() {
    let line = "service install --dry-run --bind 0.0.0.0:7420 --allow-remote --iroh \
                --iroh-relay https://relay.example --iroh-no-default-relays --provider codex \
                --data-dir /srv/kas";
    let (code, out, err) = run_fresh(ServiceKind::SystemdUser, line, "");
    assert_eq!(code, 0, "{err}");
    let expected = "ExecStart=\"/usr/local/bin/kas\" \"serve\" \"--bind\" \"0.0.0.0:7420\" \
\"--data-dir\" \"/srv/kas\" \"--provider\" \"codex\" \"--allow-remote\" \"--iroh\" \
\"--iroh-relay\" \"https://relay.example\" \"--iroh-no-default-relays\"";
    assert!(out.contains(expected), "{out}");
}

#[test]
fn token_flag_is_refused_with_the_env_hint() {
    let (dir, exec) = setup();
    let mut ctx = context(ServiceKind::SystemdUser, &exec, dir.path(), None);
    ctx.env_token = Some("from-env".to_owned());
    let (code, out, err) = run("service install --dry-run --token secret", &ctx);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(
        err.contains("KAS_UI_TOKEN") && err.contains("--token"),
        "{err}"
    );
    let (code, out, _) = run("service install --dry-run --token from-env", &ctx);
    assert_eq!(code, 0, "an env-sourced token is dropped, not refused");
    assert!(!out.contains("from-env"), "{out}");
}

#[test]
fn install_writes_unit_starts_it_and_prints_next_step() {
    let (dir, exec) = setup();
    let ctx = context(ServiceKind::SystemdUser, &exec, dir.path(), None);
    let (code, out, err) = run("service install", &ctx);
    assert_eq!(code, 0, "{err}");
    assert!(
        dir.path()
            .join("home/.config/systemd/user/kas.service")
            .exists()
    );
    assert!(dir.path().join("data/logs").is_dir());
    assert!(out.contains("kas pair"), "{out}");
    assert!(
        out.contains("loginctl enable-linger deploy"),
        "linger is off: {out}"
    );
    let calls = exec.calls.borrow();
    assert_eq!(calls[0], "systemctl --user daemon-reload");
    assert_eq!(calls[1], "systemctl --user enable --now kas.service");
}

#[test]
fn no_linger_hint_when_linger_is_on() {
    let (code, out, _) = run_fresh(ServiceKind::SystemdUser, "service install", "Linger=yes\n");
    assert_eq!(code, 0);
    assert!(!out.contains("enable-linger"), "{out}");
}

#[test]
fn second_install_replaces_and_uninstall_keeps_data() {
    let (dir, exec) = setup();
    let ctx = context(ServiceKind::SystemdUser, &exec, dir.path(), None);
    assert_eq!(run("service install", &ctx).0, 0);
    assert_eq!(run("service install --iroh", &ctx).0, 0);
    let unit = dir.path().join("home/.config/systemd/user/kas.service");
    assert!(std::fs::read_to_string(&unit).unwrap().contains("--iroh"));
    assert!(
        exec.calls
            .borrow()
            .iter()
            .any(|c| c.ends_with("try-restart kas.service"))
    );

    std::fs::write(dir.path().join("data/kas.db"), b"keep").unwrap();
    let (code, out, err) = run("service uninstall", &ctx);
    assert_eq!(code, 0, "{err}");
    assert!(!unit.exists());
    assert!(dir.path().join("data/kas.db").exists());
    assert!(out.contains("left alone"), "{out}");
}

#[test]
fn status_exit_code_follows_running_state() {
    let dir = tempfile::tempdir().unwrap();
    let active = recorder("active\n");
    let ctx = context(ServiceKind::SystemdUser, &active, dir.path(), None);
    assert_eq!(run("service status", &ctx).0, 0);
    let idle = recorder("inactive\n");
    let ctx = context(ServiceKind::SystemdUser, &idle, dir.path(), None);
    let (code, out, _) = run("service status", &ctx);
    assert_eq!(code, 3, "{out}");
}

#[test]
fn logs_tail_files_on_macos_and_use_journalctl_on_linux() {
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("data/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("kas.out.log"), "one\ntwo\nthree\n").unwrap();
    let exec = recorder("");
    let ctx = context(ServiceKind::Launchd, &exec, dir.path(), None);
    let (code, out, _) = run("service logs --lines 2", &ctx);
    assert_eq!(code, 0);
    assert!(out.contains("two\nthree") && !out.contains("one"), "{out}");

    let exec = recorder("journal text\n");
    let ctx = context(ServiceKind::SystemdUser, &exec, dir.path(), None);
    let (_, out, _) = run("service logs --lines 7", &ctx);
    assert!(out.contains("journal text"));
    assert_eq!(
        exec.calls.borrow().as_slice(),
        ["journalctl --user -u kas -n 7 --no-pager"]
    );
}

#[test]
fn path_is_copied_into_unix_units_but_not_the_windows_task() {
    let dir = tempfile::tempdir().unwrap();
    for (kind, snippet) in [
        (
            ServiceKind::SystemdUser,
            "Environment=\"PATH=/opt/bin:/usr/bin\"",
        ),
        (ServiceKind::Launchd, "<string>/opt/bin:/usr/bin</string>"),
    ] {
        let exec = recorder("");
        let ctx = context(kind, &exec, dir.path(), None);
        let (code, out, _) = run("service install --dry-run", &ctx);
        assert_eq!(code, 0);
        assert!(out.contains(snippet), "{kind:?}: {out}");
    }
    let exec = recorder("");
    let ctx = context(ServiceKind::SystemdUser, &exec, dir.path(), None);
    let (_, out, _) = run("service install", &ctx);
    assert!(out.contains("Service PATH copied from this shell"), "{out}");

    let ctx = context(ServiceKind::TaskScheduler, &exec, dir.path(), None);
    let (_, out, _) = run("service install --dry-run", &ctx);
    assert!(!out.contains("/opt/bin"), "{out}");
}

#[test]
fn windows_task_passes_log_file_and_logs_reads_it() {
    let (dir, exec) = setup();
    let ctx = context(ServiceKind::TaskScheduler, &exec, dir.path(), None);
    let (code, out, err) = run("service install --dry-run", &ctx);
    assert_eq!(code, 0, "{err}");
    // Built like the daemon builds it (host separators): a Task Scheduler path keeps the host form.
    let log = dir.path().join("data").join("logs").join("kas.log");
    assert!(out.contains("--log-file"), "{out}");
    assert!(
        out.contains(&log.to_string_lossy().replace('&', "&amp;")),
        "{out}"
    );

    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "a\nb\nc\n").unwrap();
    let (code, out, _) = run("service logs --lines 2", &ctx);
    assert_eq!(code, 0);
    assert!(out.contains("b\nc") && !out.contains("\na\n"), "{out}");
    assert!(exec.calls.borrow().is_empty());
}

#[test]
fn serve_accepts_the_supervised_flag_units_pass() {
    let serve = |args: &[&str]| {
        let mut argv = vec!["kas", "serve"];
        argv.extend_from_slice(args);
        match Cli::try_parse_from(argv).expect("parse").command {
            Commands::Serve(serve) => serve,
            _ => panic!("expected serve"),
        }
    };
    assert!(serve(&["--supervised"]).mode.supervised);
    assert!(!serve(&[]).mode.supervised);
}
