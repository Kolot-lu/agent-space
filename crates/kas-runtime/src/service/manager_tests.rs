#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::{
    Cmd, CommandExec, ExecOutput, LogSource, ServiceEnv, ServiceKind, ServiceManager, ServiceSpec,
    Step, tail_lines,
};
use crate::RuntimeError;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// Records every command and answers with a canned output.
struct FakeExec {
    calls: RefCell<Vec<String>>,
    reply: ExecOutput,
}

impl FakeExec {
    fn new(success: bool, stdout: &str) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            reply: ExecOutput {
                success,
                stdout: stdout.to_owned(),
                stderr: "boom".to_owned(),
            },
        }
    }
}

impl CommandExec for FakeExec {
    fn run(&self, cmd: &Cmd) -> Result<ExecOutput, RuntimeError> {
        self.calls.borrow_mut().push(cmd.display());
        Ok(self.reply.clone())
    }
}

/// A temp home with a fake runner that answers every command the same way.
struct Fixture {
    dir: tempfile::TempDir,
    env: ServiceEnv,
    exec: FakeExec,
}

impl Fixture {
    fn new(success: bool, stdout: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let env = ServiceEnv {
            home: dir.path().join("home"),
            config_home: dir.path().join("home/.config"),
            user: "deploy".into(),
            uid: Some(501),
        };
        Self {
            dir,
            env,
            exec: FakeExec::new(success, stdout),
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn data(&self) -> PathBuf {
        self.root().join("data")
    }

    fn manager(&self, kind: ServiceKind) -> ServiceManager<'_> {
        ServiceManager::new(kind, &self.env, &self.exec)
    }

    fn install(&self, kind: ServiceKind) -> Vec<String> {
        commands(
            &self
                .manager(kind)
                .install_steps(&spec(self.root()))
                .unwrap(),
        )
    }

    fn uninstall(&self, kind: ServiceKind) -> Vec<String> {
        commands(&self.manager(kind).uninstall_steps(&self.data()).unwrap())
    }
}

fn spec(root: &Path) -> ServiceSpec {
    ServiceSpec {
        exe: "/usr/bin/kas".into(),
        args: vec!["serve".into()],
        data_dir: root.join("data"),
        log_dir: root.join("data/logs"),
        env: Vec::new(),
    }
}

fn commands(steps: &[Step]) -> Vec<String> {
    steps
        .iter()
        .filter_map(|step| match step {
            Step::Run(cmd) | Step::TryRun(cmd) => Some(cmd.display()),
            _ => None,
        })
        .collect()
}

#[test]
fn launchd_install_and_uninstall_argv() {
    let fx = Fixture::new(true, "");
    let plist = fx
        .root()
        .join("home/Library/LaunchAgents/lu.kolot.kas.daemon.plist");
    let bootout = format!("launchctl bootout gui/501 {}", plist.display());
    let bootstrap = format!("launchctl bootstrap gui/501 {}", plist.display());
    assert_eq!(
        fx.install(ServiceKind::Launchd),
        vec![bootout.clone(), bootstrap]
    );
    assert_eq!(fx.uninstall(ServiceKind::Launchd), vec![bootout]);
}

#[test]
fn systemd_user_argv_and_restart_on_replace() {
    let fx = Fixture::new(true, "");
    let manager = fx.manager(ServiceKind::SystemdUser);
    let first = manager.install_steps(&spec(fx.root())).unwrap();
    assert_eq!(
        commands(&first),
        vec![
            "systemctl --user daemon-reload",
            "systemctl --user enable --now kas.service",
        ]
    );
    manager.apply(&first[..1]).unwrap();
    let unit = fx.root().join("home/.config/systemd/user/kas.service");
    assert!(unit.exists());

    let second = fx.install(ServiceKind::SystemdUser);
    assert_eq!(
        second.last().map(String::as_str),
        Some("systemctl --user try-restart kas.service")
    );
    let remove = manager.uninstall_steps(&fx.data()).unwrap();
    assert_eq!(
        commands(&remove),
        vec![
            "systemctl --user disable --now kas.service",
            "systemctl --user daemon-reload",
        ]
    );
    manager.apply(&remove[1..2]).unwrap();
    assert!(!unit.exists());
}

#[test]
fn start_and_stop_argv_per_kind() {
    let fx = Fixture::new(true, "");
    let plist = fx
        .root()
        .join("home/Library/LaunchAgents/lu.kolot.kas.daemon.plist");
    for (kind, start, stop) in [
        (
            ServiceKind::Launchd,
            format!("launchctl bootstrap gui/501 {}", plist.display()),
            format!("launchctl bootout gui/501 {}", plist.display()),
        ),
        (
            ServiceKind::SystemdSystem,
            "systemctl start kas.service".to_owned(),
            "systemctl stop kas.service".to_owned(),
        ),
        (
            ServiceKind::TaskScheduler,
            "schtasks /Run /TN \"KAS daemon\"".to_owned(),
            "schtasks /End /TN \"KAS daemon\"".to_owned(),
        ),
    ] {
        let manager = fx.manager(kind);
        assert_eq!(
            commands(&manager.start_steps(&fx.data()).unwrap()),
            vec![start]
        );
        assert_eq!(
            commands(&manager.stop_steps(&fx.data()).unwrap()),
            vec![stop]
        );
    }
}

#[test]
fn task_scheduler_argv() {
    let fx = Fixture::new(true, "");
    let xml = fx.data().join("kas-task.xml");
    assert_eq!(
        fx.install(ServiceKind::TaskScheduler),
        vec![
            format!(
                "schtasks /Create /XML {} /TN \"KAS daemon\" /F",
                xml.display()
            ),
            "schtasks /Run /TN \"KAS daemon\"".to_owned(),
        ]
    );
    assert_eq!(
        fx.uninstall(ServiceKind::TaskScheduler),
        vec![
            "schtasks /End /TN \"KAS daemon\"",
            "schtasks /Delete /TN \"KAS daemon\" /F",
        ]
    );
}

#[test]
fn linger_hint_only_when_linger_is_off() {
    let off = Fixture::new(true, "Linger=no\n");
    let hint = off
        .manager(ServiceKind::SystemdUser)
        .linger_hint()
        .unwrap()
        .expect("hint when linger is off");
    assert!(hint.contains("loginctl enable-linger deploy"), "{hint}");
    assert_eq!(
        off.exec.calls.borrow().as_slice(),
        ["loginctl show-user deploy --property=Linger"]
    );
    assert_eq!(
        off.manager(ServiceKind::SystemdSystem)
            .linger_hint()
            .unwrap(),
        None
    );

    let on = Fixture::new(true, "Linger=yes\n");
    assert_eq!(
        on.manager(ServiceKind::SystemdUser).linger_hint().unwrap(),
        None
    );
}

#[test]
fn status_reads_the_os_answer() {
    let active = Fixture::new(true, "active\n");
    let state = active
        .manager(ServiceKind::SystemdUser)
        .status(&active.data())
        .unwrap();
    assert!(state.running && state.detail == "active");
    assert!(!state.installed, "no unit file in the temp home");

    let loaded = Fixture::new(true, "state = running\n");
    let state = loaded
        .manager(ServiceKind::Launchd)
        .status(&loaded.data())
        .unwrap();
    assert!(state.running);
    assert_eq!(
        loaded.exec.calls.borrow().as_slice(),
        ["launchctl print gui/501/lu.kolot.kas.daemon"]
    );

    let missing = Fixture::new(false, "");
    let state = missing
        .manager(ServiceKind::TaskScheduler)
        .status(&missing.data())
        .unwrap();
    assert!(!state.installed && !state.running);
}

#[test]
fn failed_run_step_reports_command_and_stderr() {
    let fx = Fixture::new(false, "");
    let manager = fx.manager(ServiceKind::SystemdUser);
    let err = manager
        .apply(&[Step::Run(Cmd::new(
            "systemctl",
            &["--user", "daemon-reload"],
        ))])
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("systemctl --user daemon-reload") && err.contains("boom"),
        "{err}"
    );
    manager
        .apply(&[Step::TryRun(Cmd::new("systemctl", &["stop"]))])
        .unwrap();
}

#[test]
fn log_sources_per_kind() {
    let fx = Fixture::new(true, "");
    let source = |kind| fx.manager(kind).log_source(Path::new("/l"), 50);
    assert_eq!(
        source(ServiceKind::Launchd),
        LogSource::Files(vec!["/l/kas.out.log".into(), "/l/kas.err.log".into()])
    );
    assert_eq!(
        source(ServiceKind::TaskScheduler),
        LogSource::Files(vec!["/l/kas.log".into()])
    );
    assert_eq!(
        source(ServiceKind::SystemdUser),
        LogSource::Run(Cmd::new(
            "journalctl",
            &["--user", "-u", "kas", "-n", "50", "--no-pager"]
        ))
    );
}

#[test]
fn tail_keeps_the_last_lines() {
    assert_eq!(tail_lines("a\nb\nc\n", 2), "b\nc");
    assert_eq!(tail_lines("a\n", 5), "a");
}
