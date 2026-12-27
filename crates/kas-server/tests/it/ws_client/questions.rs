//! `/ui` question list, get, answer, escalate and cancel round trips.

use super::*;
use kas_domain::{AgentKind, AgentName, PermissionMode, ProjectId, RoleName};
use kas_protocol::{
    AnswerSourceDto, Command, CommandOutput, Outcome, QuestionId, QuestionStatusDto, RequestId,
};

async fn ensure_coord(harness: &UiHarness, project: ProjectId) {
    let agents = harness.agents.list(project).await.expect("agents");
    if agents
        .iter()
        .any(|agent| agent.kind() == AgentKind::Coordinator)
    {
        return;
    }
    harness
        .agents
        .spawn(
            project,
            AgentName::new("coord").expect("name"),
            RoleName::new("lead").expect("role"),
            AgentKind::Coordinator,
            kas_app::testing::sample_model(),
            PermissionMode::Manual,
        )
        .await
        .expect("coord");
}

async fn seed_open(
    harness: &UiHarness,
    agent: &kas_protocol::Agent,
    text: &str,
) -> (ProjectId, kas_domain::QuestionId) {
    let project: ProjectId = agent.project_id.as_str().parse().expect("project");
    ensure_coord(harness, project).await;
    let asker = parse_domain_agent_id(&agent.id);
    let filed = harness
        .questions
        .ask(asker, text.into(), Some("ctx".into()), false)
        .await
        .expect("ask");
    let kas_app::AskResult::Filed { id, .. } = filed else {
        panic!("expected filed");
    };
    (project, id)
}

fn question_out(outcome: Outcome) -> kas_protocol::QuestionDto {
    let Outcome::Success {
        output: CommandOutput::Question { question },
    } = outcome
    else {
        panic!("expected Question");
    };
    question
}

#[tokio::test]
async fn question_commands_round_trip_and_user_answer_source() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("questions-wire").await;
    let (project, id) = seed_open(&harness, &agent, "Where is SQL?").await;
    let wire_id = QuestionId::new(id.to_string());
    let wire_project = kas_protocol::ProjectId::new(project.to_string());

    send_request(
        &mut ws,
        RequestId(110),
        Command::ListQuestions {
            project: wire_project.clone(),
            open_only: true,
            limit: 10,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Questions { questions },
    } = expect_success(&mut ws, RequestId(110)).await
    else {
        panic!("expected Questions");
    };
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].text, "Where is SQL?");
    assert_eq!(questions[0].context.as_deref(), Some("ctx"));
    assert_eq!(questions[0].asker, agent.id);
    assert_eq!(questions[0].status, QuestionStatusDto::Open);

    send_request(
        &mut ws,
        RequestId(115),
        Command::ListMessages {
            project: wire_project.clone(),
            limit: 50,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Messages { messages },
    } = expect_success(&mut ws, RequestId(115)).await
    else {
        panic!("expected Messages");
    };
    let mail = messages
        .iter()
        .find(|message| message.kind == kas_protocol::MessageKind::Question)
        .expect("question mail");
    assert_eq!(questions[0].inbox_message.as_ref(), Some(&mail.id));

    send_request(
        &mut ws,
        RequestId(111),
        Command::GetQuestion {
            id: wire_id.clone(),
        },
    )
    .await;
    let got = question_out(expect_success(&mut ws, RequestId(111)).await);
    assert_eq!(got.id, wire_id);
    assert_eq!(got.text, "Where is SQL?");

    send_request(
        &mut ws,
        RequestId(112),
        Command::EscalateQuestion {
            id: wire_id.clone(),
            note: Some("need user".into()),
        },
    )
    .await;
    let escalated = question_out(expect_success(&mut ws, RequestId(112)).await);
    assert_eq!(escalated.status, QuestionStatusDto::Escalated);
    assert_eq!(escalated.escalate_note.as_deref(), Some("need user"));

    send_request(
        &mut ws,
        RequestId(113),
        Command::AnswerQuestion {
            id: wire_id.clone(),
            answer: "kas-store".into(),
            chosen: None,
            save_as: None,
        },
    )
    .await;
    let answered = question_out(expect_success(&mut ws, RequestId(113)).await);
    assert_eq!(answered.status, QuestionStatusDto::Answered);
    let answer = answered.answer.expect("answer");
    assert_eq!(answer.text, "kas-store");
    assert_eq!(answer.source, AnswerSourceDto::User);

    let (_project, cancel_id) = seed_open(&harness, &agent, "Cancel me?").await;
    send_request(
        &mut ws,
        RequestId(114),
        Command::CancelQuestion {
            id: QuestionId::new(cancel_id.to_string()),
        },
    )
    .await;
    let cancelled = question_out(expect_success(&mut ws, RequestId(114)).await);
    assert_eq!(cancelled.status, QuestionStatusDto::Cancelled);
}
