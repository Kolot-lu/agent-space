//! Kill path and kill notification.

use super::support::{await_status, fixture, long_script, run_heavy, seed_idle_agent};
use kas_domain::{CommandStatus, Killer, WaitMode};

#[tokio::test]
async fn kill_running_notifies_once() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "w1").await;
    fx.runner.push_script(long_script(7));
    let run = run_heavy(&fx, Some(agent.id()), WaitMode::Detached).await;
    await_status(&fx.service, run.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    let killed = fx
        .service
        .kill(run.id(), Killer::User, "too heavy".into())
        .await
        .unwrap();
    assert!(matches!(
        killed.status(),
        CommandStatus::Killed {
            by: Killer::User,
            ..
        }
    ));
    assert!(fx.runner.spawned()[0].was_killed());
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].1.contains("was killed by the user: too heavy"));
}
