//! Kill path, kill/exit race and kill notification.

use super::kill_race::{RaceProcess, race_fixture, run_heavy_on, run_server_on};
use super::support::{
    await_deliveries, await_status, fixture, long_script, quick_script, run_heavy, seed_idle_agent,
};
use kas_app::{
    AgentService, AppEvent, CommandService, MailboxService, MessageDeliverer, PanicService,
    ProjectScope,
};
use kas_domain::{CommandStatus, Killer, WaitMode};
use std::sync::Arc;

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
    let killed = kill_user(&fx.service, run.id(), "too heavy").await;
    assert_killed(&killed, "too heavy");
    assert!(fx.runner.spawned()[0].was_killed());
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].1.contains("was killed by the user: too heavy"));
}

#[tokio::test]
async fn kill_when_wait_resolves_immediately_records_killed() {
    let process = Arc::new(RaceProcess::immediate_on_kill());
    let (fx, service) = race_fixture(Arc::clone(&process)).await;
    let agent = seed_idle_agent(&fx, "kill-now").await;
    let run = run_heavy_on(&service, &fx, agent.id()).await;
    await_status(&service, run.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    let killed = kill_user(&service, run.id(), "race now").await;
    assert_killed(&killed, "race now");
    assert_eq!(finished_saves(&fx, run.id()), 1);
    await_deliveries(&fx, 1).await;
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].1.contains("was killed by the user: race now"));
}

#[tokio::test]
async fn kill_when_wait_resolves_after_kill_records_killed() {
    let process = Arc::new(RaceProcess::hold_wait());
    let (fx, service) = race_fixture(Arc::clone(&process)).await;
    let agent = seed_idle_agent(&fx, "kill-later").await;
    let run = run_heavy_on(&service, &fx, agent.id()).await;
    await_status(&service, run.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    let killed = kill_user(&service, run.id(), "race later").await;
    assert_killed(&killed, "race later");
    process.release_wait();
    await_status(&service, run.id(), CommandStatus::is_finished).await;
    assert_killed(
        &service.get(ProjectScope::Owner, run.id()).unwrap(),
        "race later",
    );
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(finished_saves(&fx, run.id()), 1);
    await_deliveries(&fx, 1).await;
    assert_eq!(fx.deliverer.recorded().len(), 1);
}

#[tokio::test]
async fn a_killed_server_publishes_killed_once_when_the_kill_finishes_it() {
    let process = Arc::new(RaceProcess::hold_wait());
    let (fx, service) = race_fixture(Arc::clone(&process)).await;
    let agent = seed_idle_agent(&fx, "server-kill").await;
    let run = run_server_on(&service, &fx, agent.id()).await;
    await_status(&service, run.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    let killed = kill_user(&service, run.id(), "stop the server").await;
    assert_killed(&killed, "stop the server");
    // The run task wakes after the kill already finished the run: it must stay quiet.
    process.release_wait();
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(killed_saves(&fx, run.id()), 1);
    assert_eq!(finished_saves(&fx, run.id()), 1);
}

#[tokio::test]
async fn a_killed_server_publishes_killed_once_when_the_exit_finishes_it_first() {
    let process = Arc::new(RaceProcess::immediate_on_kill());
    let (fx, service) = race_fixture(Arc::clone(&process)).await;
    let agent = seed_idle_agent(&fx, "server-exit").await;
    let run = run_server_on(&service, &fx, agent.id()).await;
    await_status(&service, run.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    let killed = kill_user(&service, run.id(), "stop the server").await;
    assert_killed(&killed, "stop the server");
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(killed_saves(&fx, run.id()), 1);
    assert_eq!(finished_saves(&fx, run.id()), 1);
}

#[tokio::test]
async fn panic_counts_killed_when_wait_wins_the_race() {
    let process = Arc::new(RaceProcess::immediate_on_kill());
    let (fx, service) = race_fixture(Arc::clone(&process)).await;
    let agent = seed_idle_agent(&fx, "panic-kill").await;
    let run = run_heavy_on(&service, &fx, agent.id()).await;
    await_status(&service, run.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    let mailbox = Arc::new(MailboxService::new(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
    ));
    let agents = Arc::new(AgentService::new(fx.deps.clone(), mailbox));
    let panic = PanicService::new(agents, Arc::clone(&service));
    let report = panic.panic().await;
    assert_eq!(report.killed_commands, 1);
    assert_killed(
        &service.get(ProjectScope::Owner, run.id()).unwrap(),
        "panic: all agent work stopped by the user",
    );
}

#[tokio::test]
async fn normal_exit_without_kill_stays_exited() {
    let fx = fixture().await;
    fx.runner.push_script(quick_script(vec!["done"], 0));
    let run = run_heavy(&fx, None, WaitMode::Detached).await;
    let finished = await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    assert!(matches!(
        finished.status(),
        CommandStatus::Exited { code: 0 }
    ));
}

async fn kill_user(
    service: &CommandService,
    id: kas_domain::CommandId,
    reason: &str,
) -> kas_domain::CommandRun {
    service
        .kill(ProjectScope::Owner, id, Killer::User, reason.into())
        .await
        .unwrap()
}

fn assert_killed(run: &kas_domain::CommandRun, reason: &str) {
    assert!(
        matches!(
            run.status(),
            CommandStatus::Killed {
                by: Killer::User,
                reason: got,
            } if got == reason
        ),
        "expected killed by the user ({reason}), got {:?}",
        run.status()
    );
}

fn finished_saves(fx: &super::support::Fixture, id: kas_domain::CommandId) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                AppEvent::CommandSaved { run }
                    if run.id() == id && run.status().is_finished()
            )
        })
        .count()
}

fn killed_saves(fx: &super::support::Fixture, id: kas_domain::CommandId) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                AppEvent::CommandSaved { run }
                    if run.id() == id && matches!(run.status(), CommandStatus::Killed { .. })
            )
        })
        .count()
}
