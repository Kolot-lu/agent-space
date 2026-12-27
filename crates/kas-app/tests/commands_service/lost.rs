//! Commands the last daemon left without a result.

use super::support::{
    await_status, fixture, fixture_heavy_cap_one, heavy_req, long_script, quick_script, restarted,
    run_heavy, seed_idle_agent,
};
use kas_app::ports::CommandJournalRepo;
use kas_app::{CommandService, ProjectScope};
use kas_domain::{CommandClass, CommandId, CommandStatus, Killer, WaitMode};

fn running(status: &CommandStatus) -> bool {
    matches!(status, CommandStatus::Running { .. })
}

fn status_of(service: &CommandService, id: CommandId) -> CommandStatus {
    service
        .get(ProjectScope::Owner, id)
        .unwrap()
        .status()
        .clone()
}

#[tokio::test]
async fn after_a_clean_stop_the_owner_gets_one_note_for_both_commands() {
    let fx = fixture_heavy_cap_one().await;
    let agent = seed_idle_agent(&fx, "worker").await.id();
    fx.runner.push_script(long_script(1));
    let first = run_heavy(&fx, Some(agent), WaitMode::Notify).await;
    let second = run_heavy(&fx, Some(agent), WaitMode::Notify).await;
    await_status(&fx.service, first.id(), running).await;

    fx.service.shutdown().await;

    assert_eq!(fx.deliverer.recorded().len(), 0, "nothing during the stop");
    let next = restarted(&fx);
    assert_eq!(next.report_lost().await.unwrap(), 2);
    let notices = fx.deliverer.notices();
    assert_eq!(notices.len(), 1);
    let (to, body, wake) = &notices[0];
    assert_eq!(*to, agent);
    assert!(*wake);
    assert!(body.contains(&first.id().to_string()), "{body}");
    assert!(body.contains(&second.id().to_string()), "{body}");
    assert!(body.contains("was killed when KAS stopped"), "{body}");
    assert!(body.contains("never started"), "{body}");
    assert!(matches!(
        status_of(&next, first.id()),
        CommandStatus::Killed {
            by: Killer::Guard,
            ..
        }
    ));
    assert!(matches!(
        status_of(&next, second.id()),
        CommandStatus::Cancelled { .. }
    ));
}

#[tokio::test]
async fn after_a_crash_a_running_command_is_lost_not_killed() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "worker").await.id();
    fx.runner.push_script(long_script(1));
    let run = run_heavy(&fx, Some(agent), WaitMode::Notify).await;
    await_status(&fx.service, run.id(), running).await;

    let next = restarted(&fx);
    assert_eq!(next.report_lost().await.unwrap(), 1);

    let (_, body, _) = fx.deliverer.notices().remove(0);
    assert!(body.contains("may still be running"), "{body}");
    assert!(!body.contains("killed"), "{body}");
    assert!(matches!(
        status_of(&next, run.id()),
        CommandStatus::Failed { .. }
    ));
}

#[tokio::test]
async fn a_second_start_sends_nothing() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "worker").await.id();
    fx.runner.push_script(long_script(1));
    run_heavy(&fx, Some(agent), WaitMode::Notify).await;
    restarted(&fx).report_lost().await.unwrap();

    assert_eq!(restarted(&fx).report_lost().await.unwrap(), 0);
    assert_eq!(fx.deliverer.notices().len(), 1);
}

#[tokio::test]
async fn an_entry_stays_until_its_note_is_saved() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "worker").await.id();
    fx.runner.push_script(long_script(1));
    run_heavy(&fx, Some(agent), WaitMode::Notify).await;
    fx.deliverer.fail_next();

    assert_eq!(restarted(&fx).report_lost().await.unwrap(), 0);

    assert_eq!(restarted(&fx).report_lost().await.unwrap(), 1);
}

#[tokio::test]
async fn detached_runs_and_servers_do_not_wake_their_owner() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "worker").await.id();
    fx.runner.push_script(long_script(1));
    fx.runner.push_script(long_script(2));
    run_heavy(&fx, Some(agent), WaitMode::Detached).await;
    let mut server = heavy_req(&fx, Some(agent), WaitMode::Notify);
    server.class = Some(CommandClass::Server);
    fx.service.run(server).await.unwrap();

    restarted(&fx).report_lost().await.unwrap();

    let notices = fx.deliverer.notices();
    assert_eq!(notices.len(), 1);
    assert!(!notices[0].2, "no wake");
}

#[tokio::test]
async fn a_finished_command_leaves_the_journal() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "worker").await.id();
    fx.runner.push_script(quick_script(vec!["ok"], 0));
    let run = run_heavy(&fx, Some(agent), WaitMode::Notify).await;
    await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    super::support::await_deliveries(&fx, 1).await;
    super::support::eventually("an empty journal", async || {
        let left = fx.journal.list().await.unwrap();
        if left.is_empty() { Ok(()) } else { Err(left) }
    })
    .await;
}

#[tokio::test]
async fn a_broken_journal_does_not_fail_a_command() {
    let fx = fixture().await;
    fx.journal.break_writes();
    fx.runner.push_script(quick_script(vec!["ok"], 0));

    let run = run_heavy(&fx, None, WaitMode::Detached).await;

    await_status(&fx.service, run.id(), |status| {
        matches!(status, CommandStatus::Exited { code: 0 })
    })
    .await;
}

#[tokio::test]
async fn a_removed_agent_gets_no_note_about_lost_commands() {
    let fx = fixture().await;
    let mut agent = seed_idle_agent(&fx, "worker").await;
    fx.runner.push_script(long_script(1));
    let run = run_heavy(&fx, Some(agent.id()), WaitMode::Notify).await;
    await_status(&fx.service, run.id(), running).await;
    fx.service.shutdown().await;
    agent.apply(kas_domain::AgentCommand::Stop).unwrap();
    agent.remove(time::OffsetDateTime::UNIX_EPOCH).unwrap();
    fx.deps.agents.save(&agent).await.unwrap();

    restarted(&fx).report_lost().await.unwrap();

    assert_eq!(fx.deliverer.notices(), []);
    assert_eq!(fx.deliverer.recorded().len(), 0);
}
