//! `/ui` session policy, session slots and sleep/wake commands.

use super::*;
use kas_protocol::{LiveCap, SessionPolicy, SessionSlots};
use kas_server::testing::request_outcome as request;

async fn slots(ws: &mut kas_server::testing::WsStream, id: u32) -> SessionSlots {
    let Outcome::Success {
        output: CommandOutput::SessionSlots { slots },
    } = request(ws, id, Command::GetSessionSlots).await
    else {
        panic!("expected SessionSlots");
    };
    slots
}

async fn agent_status(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    command: Command,
) -> AgentStatus {
    let Outcome::Success {
        output: CommandOutput::Agent { agent },
    } = request(ws, id, command).await
    else {
        panic!("expected Agent");
    };
    agent.status
}

fn error_code(outcome: Outcome) -> ErrorCode {
    let Outcome::Failure { error } = outcome else {
        panic!("expected a failure, got {outcome:?}");
    };
    error.code
}

#[tokio::test]
async fn session_policy_round_trips_and_sets_the_cap() {
    let (mut ws, _harness) = connect_welcomed("secret").await;

    let Outcome::Success {
        output: CommandOutput::SessionPolicy { policy, auto_cap },
    } = request(&mut ws, 2, Command::GetSessionPolicy).await
    else {
        panic!("expected SessionPolicy");
    };
    assert_eq!(policy.live_cap, LiveCap::Auto);
    assert!(auto_cap >= 1, "auto cap {auto_cap}");

    let manual = SessionPolicy {
        worker_idle_minutes: 5,
        coordinator_idle_minutes: 0,
        sleep_on_task_done: false,
        live_cap: LiveCap::Manual { cap: 3 },
    };
    let Outcome::Success {
        output: CommandOutput::SessionPolicy { policy, .. },
    } = request(&mut ws, 3, Command::SetSessionPolicy { policy: manual }).await
    else {
        panic!("expected SessionPolicy");
    };
    assert_eq!(policy, manual);

    let manual_slots = slots(&mut ws, 4).await;
    assert_eq!(
        (manual_slots.live, manual_slots.cap, manual_slots.asleep),
        (0, 3, 0)
    );
    assert_eq!(manual_slots.queued, Vec::new());

    let invalid = SessionPolicy {
        live_cap: LiveCap::Manual { cap: 0 },
        ..manual
    };
    let outcome = request(&mut ws, 5, Command::SetSessionPolicy { policy: invalid }).await;
    assert_eq!(error_code(outcome), ErrorCode::BadRequest);
}

#[tokio::test]
async fn sleep_closes_the_session_and_wake_restarts_it() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secret").await;

    let status = agent_status(
        &mut ws,
        30,
        Command::SleepAgent {
            agent: agent.id.clone(),
        },
    )
    .await;
    assert_eq!(status, AgentStatus::Asleep);
    let asleep = slots(&mut ws, 31).await;
    assert_eq!((asleep.live, asleep.asleep), (0, 1));

    let outcome = request(
        &mut ws,
        32,
        Command::StartQueuedNow {
            agent: agent.id.clone(),
        },
    )
    .await;
    assert_eq!(error_code(outcome), ErrorCode::NotFound);

    let status = agent_status(
        &mut ws,
        33,
        Command::WakeAgent {
            agent: agent.id.clone(),
        },
    )
    .await;
    assert_ne!(status, AgentStatus::Asleep);
    assert_eq!(slots(&mut ws, 34).await.asleep, 0);
}
