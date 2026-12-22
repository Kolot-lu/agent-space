//! `/ui` notification switches and `NoticeRaised` pushes.

use super::*;
use kas_app::{AppEvent, Notice, NoticeKind};
use kas_protocol::{NoticeKindDto, NotifyEventDto};

async fn switches(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    command: Command,
) -> Vec<NotifyEventDto> {
    send_request(ws, RequestId(id), command).await;
    let Outcome::Success {
        output: CommandOutput::NotifySettings { events },
    } = expect_success(ws, RequestId(id)).await
    else {
        panic!("expected NotifySettings");
    };
    events
}

fn state(events: &[NotifyEventDto], kind: NoticeKindDto) -> bool {
    events
        .iter()
        .find(|item| item.kind == kind)
        .expect("kind")
        .enabled
}

#[tokio::test]
async fn event_switches_start_at_design_defaults_and_round_trip() {
    let (mut ws, _harness) = connect_welcomed("tok").await;
    let events = switches(&mut ws, 1, Command::GetNotifySettings).await;
    assert_eq!(events.len(), 7);
    assert!(state(&events, NoticeKindDto::NeedsInput));
    assert!(!state(&events, NoticeKindDto::TaskDone));

    let events = switches(
        &mut ws,
        2,
        Command::SetNotifyEvent {
            kind: NoticeKindDto::TaskDone,
            enabled: true,
        },
    )
    .await;
    assert!(state(&events, NoticeKindDto::TaskDone));
    let events = switches(
        &mut ws,
        3,
        Command::SetNotifyEvent {
            kind: NoticeKindDto::NeedsInput,
            enabled: false,
        },
    )
    .await;
    assert!(!state(&events, NoticeKindDto::NeedsInput));
    let again = switches(&mut ws, 4, Command::GetNotifySettings).await;
    assert_eq!(again, events);
}

#[tokio::test]
async fn notice_raised_on_the_bus_reaches_the_ui_connection() {
    let (mut ws, harness) = connect_welcomed("tok").await;
    let project = kas_domain::ProjectId::from_uuid(uuid::Uuid::from_u128(1));
    harness.deps.bus.publish(AppEvent::NoticeRaised(Notice {
        id: "n1".into(),
        kind: NoticeKind::TaskFailed,
        project,
        agent: None,
        task: None,
        question: None,
        title: "Checkout failed".into(),
        body: "In Shop".into(),
    }));
    loop {
        match recv_server(&mut ws).await {
            kas_protocol::ServerMessage::Event {
                event: Event::NoticeRaised(notice),
            } => {
                assert_eq!(notice.id, "n1");
                assert_eq!(notice.kind, NoticeKindDto::TaskFailed);
                assert_eq!(notice.title, "Checkout failed");
                return;
            }
            kas_protocol::ServerMessage::Event { .. } => {}
            other => panic!("expected NoticeRaised, got {other:?}"),
        }
    }
}
