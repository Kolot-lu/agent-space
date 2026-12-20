//! Add, approve, edit and retire `/ui` rule commands.

use super::{
    add_rule, edit_rule, get_rule, list_rules, retire_rule, seed_proposal, setup_rule_projects,
    wire_input,
};
use crate::ws_client::*;
use kas_protocol::{MemoryRecordId, RecordStatus};

#[tokio::test]
async fn add_list_edit_and_retire_rule() {
    let mut env = setup_rule_projects().await;
    let added = add_rule(&mut env.socket, &env.home, "Use squash merges").await;
    assert_eq!(added.status, RecordStatus::Active);
    let listed = list_rules(&mut env.socket, &env.home, RequestId(3)).await;
    assert!(
        listed.iter().any(|rule| rule.record_id == added.record_id),
        "{listed:?}"
    );
    let successor = edit_rule(&mut env.socket, &env.home, &added.record_id).await;
    let loaded = get_rule(&mut env.socket, &env.home, &successor, RequestId(5)).await;
    assert_eq!(loaded.1.len(), 2, "{:?}", loaded.1);
    retire_rule(&mut env.socket, &env.home, &loaded.0.record_id).await;
}

#[tokio::test]
async fn approve_proposal_with_edit() {
    let mut env = setup_rule_projects().await;
    let proposed = seed_proposal(&env).await;
    send_request(
        &mut env.socket,
        RequestId(10),
        Command::ApproveRule {
            project_id: env.home.clone(),
            rule_id: MemoryRecordId::new(proposed.to_string()),
            edit: Some(wire_input("Edited squash title")),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rule { rule, .. },
    } = expect_success(&mut env.socket, RequestId(10)).await
    else {
        panic!("expected ApproveRule");
    };
    assert_eq!(rule.status, RecordStatus::Active);
    assert_eq!(rule.title, "Edited squash title");
}
