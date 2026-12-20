//! `/ui` rule commands: shared setup, wire helpers and change-event wait.

mod checks;
mod hygiene;
mod import;
mod writes;

use super::*;
use kas_app::RuleInput;
use kas_domain::{ProjectId as DomainProjectId, RuleScope, RuleSource, Sender};
use kas_protocol::{MemoryRecordId, RuleInput as WireInput, RuleScope as WireScope, RuleView};
use std::time::Duration;

pub(super) struct RuleEnv {
    pub(super) socket: kas_server::testing::WsStream,
    ui: UiHarness,
    _git_home: tempfile::TempDir,
    _git_away: tempfile::TempDir,
    pub(super) home: kas_protocol::ProjectId,
    pub(super) away: kas_protocol::ProjectId,
}

pub(super) async fn setup_rule_projects() -> RuleEnv {
    let (mut socket, ui) = connect_welcomed("secret").await;
    let git_home = make_git_dir();
    let git_away = make_git_dir();
    let home = create_project(
        &mut socket,
        "Rules home",
        git_home.path().to_string_lossy().into_owned(),
    )
    .await;
    let away = create_project(
        &mut socket,
        "Rules away",
        git_away.path().to_string_lossy().into_owned(),
    )
    .await;
    RuleEnv {
        socket,
        ui,
        _git_home: git_home,
        _git_away: git_away,
        home,
        away,
    }
}

pub(super) fn wire_input(title: &str) -> WireInput {
    WireInput {
        title: title.into(),
        body: title.into(),
        scope: WireScope::Project,
        tags: Vec::new(),
        reason: None,
    }
}

pub(super) async fn add_rule(
    socket: &mut kas_server::testing::WsStream,
    home: &kas_protocol::ProjectId,
    title: &str,
) -> RuleView {
    send_request(
        socket,
        RequestId(2),
        Command::AddRule {
            project_id: home.clone(),
            input: wire_input(title),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rule { rule, .. },
    } = expect_success(socket, RequestId(2)).await
    else {
        panic!("expected AddRule");
    };
    rule
}

pub(super) async fn add_glob_rule(
    socket: &mut kas_server::testing::WsStream,
    home: &kas_protocol::ProjectId,
) {
    send_request(
        socket,
        RequestId(13),
        Command::AddRule {
            project_id: home.clone(),
            input: WireInput {
                title: "Dead glob".into(),
                body: "Dead glob".into(),
                scope: WireScope::Glob {
                    value: "nope/**".into(),
                },
                tags: Vec::new(),
                reason: None,
            },
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rule { .. },
    } = expect_success(socket, RequestId(13)).await
    else {
        panic!("expected glob AddRule");
    };
}

pub(super) async fn list_rules(
    socket: &mut kas_server::testing::WsStream,
    home: &kas_protocol::ProjectId,
    id: RequestId,
) -> Vec<RuleView> {
    send_request(
        socket,
        id,
        Command::ListRules {
            project_id: home.clone(),
            statuses: Vec::new(),
            tag: None,
            scope: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rules { rules },
    } = expect_success(socket, id).await
    else {
        panic!("expected ListRules");
    };
    rules
}

pub(super) async fn edit_rule(
    socket: &mut kas_server::testing::WsStream,
    home: &kas_protocol::ProjectId,
    rule_id: &MemoryRecordId,
) -> MemoryRecordId {
    send_request(
        socket,
        RequestId(4),
        Command::EditRule {
            project_id: home.clone(),
            rule_id: rule_id.clone(),
            input: wire_input("Use squash merges always"),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rule { rule, .. },
    } = expect_success(socket, RequestId(4)).await
    else {
        panic!("expected EditRule");
    };
    assert_ne!(rule.record_id, *rule_id);
    rule.record_id
}

pub(super) async fn get_rule(
    socket: &mut kas_server::testing::WsStream,
    home: &kas_protocol::ProjectId,
    rule_id: &MemoryRecordId,
    id: RequestId,
) -> (RuleView, Vec<kas_protocol::RecordVersion>) {
    send_request(
        socket,
        id,
        Command::GetRule {
            project_id: home.clone(),
            rule_id: rule_id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rule { rule, history },
    } = expect_success(socket, id).await
    else {
        panic!("expected GetRule");
    };
    (rule, history)
}

pub(super) async fn retire_rule(
    socket: &mut kas_server::testing::WsStream,
    home: &kas_protocol::ProjectId,
    rule_id: &MemoryRecordId,
) {
    send_request(
        socket,
        RequestId(6),
        Command::RetireRule {
            project_id: home.clone(),
            rule_id: rule_id.clone(),
            reason: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(socket, RequestId(6)).await
    else {
        panic!("expected RetireRule");
    };
}

pub(super) async fn seed_proposal(env: &RuleEnv) -> kas_domain::MemoryRecordId {
    let project = env
        .home
        .as_str()
        .parse::<DomainProjectId>()
        .expect("project");
    env.ui
        .rules
        .propose(
            project,
            Sender::User,
            RuleSource::Coordinator,
            RuleInput {
                title: "Old proposal".into(),
                body: "Old proposal".into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: Some("wait".into()),
            },
        )
        .await
        .expect("propose")
        .record
        .id()
}

pub(super) async fn await_rules_changed(
    socket: &mut kas_server::testing::WsStream,
    home: &kas_protocol::ProjectId,
) {
    let mut got_reply = false;
    let mut got_event = false;
    let mut remaining = 20;
    while remaining > 0 && !(got_reply && got_event) {
        remaining -= 1;
        let Some(message) = recv_server_timeout(socket, Duration::from_secs(2)).await else {
            break;
        };
        match message {
            ServerMessage::Response {
                id: RequestId(20),
                outcome: Outcome::Success { .. },
            } => got_reply = true,
            ServerMessage::Event {
                event: Event::RulesChanged { project_id },
            } if &project_id == home => got_event = true,
            _ => {}
        }
    }
    assert!(got_reply, "add rule response");
    assert!(got_event, "rules_changed");
}
