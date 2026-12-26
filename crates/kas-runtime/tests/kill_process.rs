//! `kill_process`: a group leader goes down with its group, any other process alone.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::process_alive;
use kas_runtime::kill_process;
use std::time::Duration;

fn sleeper(own_group: bool) -> tokio::process::Child {
    let mut command = tokio::process::Command::new("sleep");
    command.arg("600").kill_on_drop(true);
    if own_group {
        command.process_group(0);
    }
    command.spawn().expect("spawn")
}

#[tokio::test]
async fn a_process_that_is_not_a_group_leader_is_killed_by_its_pid() {
    let mut child = sleeper(false);
    let pid = child.id().expect("pid");
    assert!(process_alive(pid));
    kill_process(pid).await.expect("kill");
    let status = tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .expect("exited in time")
        .expect("wait");
    assert!(!status.success());
    assert!(
        process_alive(std::process::id()),
        "this test's own group was not signalled"
    );
}

#[tokio::test]
async fn a_group_leader_takes_its_children_down() {
    let mut command = tokio::process::Command::new("sh");
    command
        .args(["-c", "sleep 600 & echo $!; wait"])
        .stdout(std::process::Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    let mut leader = command.spawn().expect("spawn");
    let pid = leader.id().expect("pid");
    let mut out = String::new();
    {
        use tokio::io::AsyncBufReadExt;
        let stdout = leader.stdout.take().expect("stdout");
        tokio::io::BufReader::new(stdout)
            .read_line(&mut out)
            .await
            .expect("grandchild pid");
    }
    let grandchild: u32 = out.trim().parse().expect("pid");
    kill_process(pid).await.expect("kill");
    let _ = tokio::time::timeout(Duration::from_secs(5), leader.wait()).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while process_alive(grandchild) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "grandchild still alive"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
