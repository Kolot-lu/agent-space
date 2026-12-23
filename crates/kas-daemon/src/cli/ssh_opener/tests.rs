#![allow(clippy::expect_used)]

use super::*;
use std::os::unix::fs::PermissionsExt;

/// A stand-in ssh that logs its arguments, then listens on the forwarded port like a healthy one.
fn fake_ssh(dir: &std::path::Path, log: &std::path::Path) -> PathBuf {
    let script = format!(
        "#!/bin/sh\necho \"$@\" > {}\nport=$(echo \"$3\" | cut -d: -f2)\nexec python3 -c \"import socket,sys,time\ns=socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)\ns.bind(('127.0.0.1', int(sys.argv[1]))); s.listen(5); time.sleep(600)\" \"$port\"\n",
        log.display()
    );
    let path = dir.join("fake-ssh");
    std::fs::write(&path, script).expect("script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

#[tokio::test]
async fn the_tunnel_is_a_multiplexing_master_with_a_short_control_socket() {
    let dir = tempfile::tempdir().expect("dir");
    let log = dir.path().join("argv");
    let program = fake_ssh(dir.path(), &log);
    let sockets = tempfile::Builder::new()
        .prefix("k")
        .tempdir_in("/tmp")
        .expect("sockets");
    let opener = SshOpener::with_program(&program, sockets.path().to_path_buf());
    let transport = Transport::Ssh {
        target: "user@example.invalid".into(),
        port: None,
        identity_file: None,
        remote_port: 7420,
    };
    let tunnel = opener.open(&transport).await.expect("open");
    assert_eq!(tunnel.path(), ConnectPath::Ssh);
    let argv = std::fs::read_to_string(&log).expect("argv");
    let socket = format!("ControlPath={}/cm-%C", sockets.path().display());
    for wanted in ["ControlMaster=auto", socket.as_str(), "ControlPersist=no"] {
        assert!(argv.contains(wanted), "{wanted} missing from {argv}");
    }
    assert!(argv.trim_end().ends_with("user@example.invalid"));
}
