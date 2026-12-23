use super::*;

fn spec() -> SshForwardSpec {
    SshForwardSpec {
        target: "user@example.invalid".into(),
        port: Some(2222),
        identity_file: None,
        remote_port: 7420,
        control_path: Some("/run/kas/cm-%C".into()),
    }
}

#[test]
fn forward_argv_is_exact() {
    let args = control_args(&spec(), "forward", 41000, 5173).expect("args");
    assert_eq!(
        args,
        [
            "-O",
            "forward",
            "-L",
            "127.0.0.1:41000:127.0.0.1:5173",
            "-S",
            "/run/kas/cm-%C",
            "-o",
            "BatchMode=yes",
            "-p",
            "2222",
            "user@example.invalid",
        ]
    );
}

#[test]
fn cancel_argv_differs_only_in_the_operation() {
    let forward = control_args(&spec(), "forward", 41000, 5173).expect("forward");
    let mut cancel = control_args(&spec(), "cancel", 41000, 5173).expect("cancel");
    assert_eq!(cancel[1], "cancel");
    cancel[1] = "forward".into();
    assert_eq!(cancel, forward);
}

#[test]
fn control_argv_refuses_option_like_targets_and_a_missing_socket() {
    let bad = SshForwardSpec {
        target: "-oProxyCommand=x".into(),
        ..spec()
    };
    assert!(control_args(&bad, "forward", 1, 2).is_err());
    let none = SshForwardSpec {
        control_path: None,
        ..spec()
    };
    assert!(control_args(&none, "forward", 1, 2).is_err());
}

#[test]
fn the_per_forward_process_argv_is_the_tunnel_argv_with_its_own_ports() {
    let own = SshForwardSpec {
        remote_port: 5173,
        control_path: None,
        ..spec()
    };
    assert_eq!(
        own.args(41000).expect("args"),
        [
            "-N",
            "-L",
            "127.0.0.1:41000:127.0.0.1:5173",
            "-o",
            "BatchMode=yes",
            "-o",
            "ExitOnForwardFailure=yes",
            "-o",
            "ServerAliveInterval=15",
            "-p",
            "2222",
            "user@example.invalid",
        ]
    );
}

#[cfg(unix)]
#[test]
fn the_control_socket_path_stays_under_the_unix_limit_for_a_long_directory() {
    let long = std::env::temp_dir().join("a".repeat(120));
    let template = control_path_template(&long)
        .expect("template")
        .expect("unix has one");
    let expanded = template.replace("%C", &"0".repeat(HASH_LEN));
    assert!(
        expanded.len() + BIND_SUFFIX_LEN <= SOCKET_PATH_LIMIT,
        "{expanded}"
    );
    assert!(template.ends_with("/cm-%C"));
    std::fs::remove_dir_all(Path::new(&template).parent().expect("dir")).expect("clean");
}

#[cfg(unix)]
#[test]
fn a_short_directory_is_used_as_is() {
    let dir = tempfile::Builder::new()
        .prefix("k")
        .tempdir_in("/tmp")
        .expect("dir");
    let template = control_path_template(dir.path())
        .expect("template")
        .expect("unix has one");
    assert_eq!(template, format!("{}/cm-%C", dir.path().display()));
}

#[test]
fn the_hash_is_stable() {
    assert_eq!(fnv1a("abc"), fnv1a("abc"));
    assert_ne!(fnv1a("abc"), fnv1a("abd"));
}
