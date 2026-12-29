#![allow(clippy::expect_used)]

use super::*;

/// Writes an executable shell script. Another process writes the file, so that no test thread's
/// fork holds it open for writing while it is started.
fn fake_shell(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("shell");
    let status = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            r#"printf '#!/bin/sh\n%s\n' "$1" > "$0" && chmod +x "$0""#,
        ])
        .arg(&path)
        .arg(body)
        .status()
        .expect("write the script");
    assert!(status.success());
    path
}

/// What a real shell does with `-i -l -c <command>`.
const RUN_THE_COMMAND: &str = r#"eval "$4""#;

async fn ask_fake(body: &str, current: &str, timeout: Duration) -> (tempfile::TempDir, LoginPath) {
    let home = tempfile::tempdir().expect("home");
    std::fs::create_dir_all(home.path().join(".cargo/bin")).expect("tool folder");
    let shell = fake_shell(home.path(), body);
    let found = login_path(
        Some(shell),
        Some(OsStr::new(current)),
        Some(home.path()),
        timeout,
    )
    .await;
    (home, found)
}

async fn gone(pid_file: &Path) -> bool {
    let pid = std::fs::read_to_string(pid_file).expect("pid file");
    for _ in 0..100 {
        let alive = std::process::Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(Stdio::null())
            .status()
            .expect("kill -0")
            .success();
        if !alive {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

#[tokio::test]
async fn the_shells_order_wins_and_missing_folders_are_appended() {
    let body = format!(
        "echo 'welcome: /not/this'\nPATH=/tools/bin:/usr/bin:/tools/bin\nexport PATH\n{RUN_THE_COMMAND}\necho bye"
    );
    let (_home, found) = ask_fake(&body, "/usr/bin:/bin", Duration::from_secs(20)).await;

    assert_eq!(found.warning, None);
    assert_eq!(found.path, "/tools/bin:/usr/bin:/bin");
}

#[tokio::test]
async fn a_hanging_shell_is_ended_with_its_children() {
    let dir = tempfile::tempdir().expect("dir");
    let pid_file = dir.path().join("pid");
    let body = format!("sleep 600 &\necho $! > '{}'\nsleep 600", pid_file.display());

    let (home, found) = ask_fake(&body, "/usr/bin", Duration::from_secs(2)).await;

    let warning = found.warning.expect("warning");
    assert!(warning.contains("did not answer"), "{warning}");
    let folders: Vec<PathBuf> = std::env::split_paths(&found.path).collect();
    assert_eq!(folders[0], Path::new("/usr/bin"));
    assert!(folders.contains(&home.path().join(".cargo/bin")));
    assert!(
        !folders.contains(&home.path().join(".local/bin")),
        "missing"
    );
    assert!(gone(&pid_file).await, "the child stayed");
}

#[tokio::test]
async fn a_child_that_stays_neither_delays_the_answer_nor_survives() {
    let dir = tempfile::tempdir().expect("dir");
    let pid_file = dir.path().join("pid");
    let body = format!(
        "sleep 600 &\necho $! > '{}'\nPATH=/tools/bin\n{RUN_THE_COMMAND}\nwait",
        pid_file.display()
    );

    let (_home, found) = ask_fake(&body, "", Duration::from_secs(20)).await;

    assert_eq!(found.warning, None);
    assert_eq!(found.path, "/tools/bin");
    assert!(gone(&pid_file).await, "the child stayed");
}

#[tokio::test]
async fn a_failing_shell_leaves_the_current_path_and_the_usual_folders() {
    let (home, found) = ask_fake("echo broken\nexit 3", "/usr/bin", Duration::from_secs(20)).await;

    assert_eq!(found.warning.as_deref(), Some("the shell printed no PATH"));
    assert!(
        std::env::split_paths(&found.path).any(|folder| folder == home.path().join(".cargo/bin"))
    );
}

#[tokio::test]
async fn a_shell_that_cannot_start_is_reported() {
    let missing = PathBuf::from("/no/such/shell");
    let found = login_path(
        Some(missing),
        Some(OsStr::new("/usr/bin")),
        None,
        Duration::from_secs(5),
    )
    .await;

    let warning = found.warning.expect("warning");
    assert!(
        warning.starts_with("could not start the shell"),
        "{warning}"
    );
}

#[test]
fn the_account_shell_is_read_from_either_lookup() {
    let dscl = account_shell_line(b"UserShell: /bin/zsh\n");
    let getent = account_shell_line(b"me:x:1000:1000::/home/me:/usr/bin/fish\n");

    assert_eq!(dscl.as_deref(), Some("/bin/zsh"));
    assert_eq!(getent.as_deref(), Some("/usr/bin/fish"));
    assert_eq!(account_shell_line(b"UserShell:\n"), None);
}

#[tokio::test]
async fn the_account_name_comes_from_the_system() {
    let name = account_name(Duration::from_secs(5)).await.expect("name");
    assert!(
        !name.is_empty() && !name.contains(char::is_whitespace),
        "{name:?}"
    );
}

#[test]
fn only_a_finished_line_is_a_name() {
    assert_eq!(first_line(b"me\n"), Some("me".to_owned()));
    assert_eq!(first_line(b"me"), None);
    assert_eq!(first_line(b"\n"), None);
}

#[tokio::test]
async fn the_asked_shell_is_returned_for_the_child() {
    let body = format!("PATH=/tools/bin\nexport PATH\n{RUN_THE_COMMAND}");
    let (home, found) = ask_fake(&body, "/usr/bin", Duration::from_secs(20)).await;
    assert_eq!(found.shell, Some(home.path().join("shell")));
}
