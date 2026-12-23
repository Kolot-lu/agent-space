//! The ssh forward process: fake ssh stand-in and an ignored real-ssh test.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_runtime::{SshForward, SshForwardSpec};

fn spec(target: &str) -> SshForwardSpec {
    SshForwardSpec {
        target: target.into(),
        port: None,
        identity_file: None,
        remote_port: 7420,
        control_path: None,
    }
}

#[cfg(unix)]
fn fake_ssh(dir: &std::path::Path, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("fake-ssh");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

/// Listens on the forwarded port like a healthy ssh would.
#[cfg(unix)]
const LISTENER: &str = r#"port=$(echo "$3" | cut -d: -f2)
exec python3 -c "import socket,sys,time
s=socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(('127.0.0.1', int(sys.argv[1]))); s.listen(5); time.sleep(600)" "$port""#;

#[cfg(unix)]
async fn open_listening() -> (tempfile::TempDir, SshForward) {
    let dir = tempfile::tempdir().expect("dir");
    let program = fake_ssh(dir.path(), LISTENER);
    let forward = SshForward::open_program(&program, &spec("user@example.invalid"))
        .await
        .expect("open");
    (dir, forward)
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("ps");
    let stat = String::from_utf8_lossy(&out.stdout);
    let stat = stat.trim();
    !stat.is_empty() && !stat.starts_with('Z')
}

#[cfg(unix)]
#[tokio::test]
async fn open_waits_for_the_port_and_drop_leaves_no_child() {
    let (_dir, forward) = open_listening().await;
    let pid = forward.pid();
    assert!(
        tokio::net::TcpStream::connect(("127.0.0.1", forward.local_port()))
            .await
            .is_ok()
    );
    assert!(alive(pid));
    drop(forward);
    for _ in 0..60 {
        if !alive(pid) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("ssh child {pid} survived the drop");
}

#[cfg(unix)]
#[tokio::test]
async fn close_kills_the_child() {
    let (_dir, forward) = open_listening().await;
    let pid = forward.pid();
    forward.close().await;
    assert!(!alive(pid));
}

#[cfg(unix)]
#[tokio::test]
async fn early_exit_reports_stderr_and_the_key_hint() {
    let dir = tempfile::tempdir().expect("dir");
    let program = fake_ssh(
        dir.path(),
        "echo 'user@host: Permission denied (publickey).' >&2\nexit 255",
    );
    let Err(err) = SshForward::open_program(&program, &spec("user@example.invalid")).await else {
        panic!("must fail");
    };
    let text = err.to_string();
    assert!(text.contains("Permission denied"), "{text}");
    assert!(text.contains("ssh agent"), "{text}");
}

/// Needs a reachable sshd with key login. Run with
/// `KAS_TEST_SSH_TARGET=user@host cargo test -p kas-runtime --test ssh_forward -- --ignored`
/// where the remote machine listens on 7420.
#[tokio::test]
#[ignore = "needs a real ssh target in KAS_TEST_SSH_TARGET"]
async fn real_ssh_opens_a_forward() {
    let target = std::env::var("KAS_TEST_SSH_TARGET").expect("KAS_TEST_SSH_TARGET");
    let forward = SshForward::open(&spec(&target)).await.expect("open");
    assert!(forward.local_port() > 0);
    forward.close().await;
}
