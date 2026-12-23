//! Extra forwards on a device connection, against a stand-in `ssh` that records its argv.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_runtime::{SshForwardSet, SshForwardSpec};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn spec(control: Option<&str>) -> SshForwardSpec {
    SshForwardSpec {
        target: "user@example.invalid".into(),
        port: None,
        identity_file: None,
        remote_port: 7420,
        control_path: control.map(Into::into),
    }
}

fn fake_ssh(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("fake-ssh");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

async fn wait_for_lines(log: &Path, count: usize) -> Vec<String> {
    for _ in 0..400 {
        let text = std::fs::read_to_string(log).unwrap_or_default();
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        if lines.len() >= count {
            return lines;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("ssh was not called {count} times");
}

#[tokio::test]
async fn add_and_cancel_call_ssh_against_the_control_socket() {
    let dir = tempfile::tempdir().expect("dir");
    let log = dir.path().join("calls");
    let program = fake_ssh(dir.path(), &format!("echo \"$@\" >> {}", log.display()));
    let set = SshForwardSet::with_program(&program, spec(Some("/run/kas/cm-%C")));
    set.add(41000, 5173).await.expect("add");
    set.cancel(41000, 5173);
    let lines = wait_for_lines(&log, 2).await;
    assert_eq!(
        lines[0],
        "-O forward -L 127.0.0.1:41000:127.0.0.1:5173 -S /run/kas/cm-%C -o BatchMode=yes user@example.invalid"
    );
    assert_eq!(
        lines[1],
        "-O cancel -L 127.0.0.1:41000:127.0.0.1:5173 -S /run/kas/cm-%C -o BatchMode=yes user@example.invalid"
    );
}

#[tokio::test]
async fn a_refused_forward_reports_the_ssh_error() {
    let dir = tempfile::tempdir().expect("dir");
    let program = fake_ssh(
        dir.path(),
        "echo 'bind: Address already in use' >&2\nexit 255",
    );
    let set = SshForwardSet::with_program(&program, spec(Some("/run/kas/cm-%C")));
    let err = set.add(41000, 5173).await.expect_err("refused");
    assert!(err.to_string().contains("Address already in use"), "{err}");
}

#[tokio::test]
async fn without_a_control_socket_each_forward_is_its_own_process_killed_on_cancel() {
    let dir = tempfile::tempdir().expect("dir");
    let pid_file = dir.path().join("pid");
    let program = fake_ssh(
        dir.path(),
        &format!(
            "echo $$ > {}\nport=$(echo \"$3\" | cut -d: -f2)\nexec python3 -c \"import socket,sys,time\ns=socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)\ns.bind(('127.0.0.1', int(sys.argv[1]))); s.listen(5); time.sleep(600)\" \"$port\"",
            pid_file.display()
        ),
    );
    let local = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("probe");
        probe.local_addr().expect("addr").port()
    };
    let set = SshForwardSet::with_program(&program, spec(None));
    set.add(local, 5173).await.expect("add");
    assert!(
        tokio::net::TcpStream::connect(("127.0.0.1", local))
            .await
            .is_ok()
    );
    set.cancel(local, 5173);
    for _ in 0..200 {
        if tokio::net::TcpStream::connect(("127.0.0.1", local))
            .await
            .is_err()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the forward process was not killed");
}
