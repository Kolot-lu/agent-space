//! Stale rules, conflicts, live check, foreign-project lookup and change events.

use super::{add_glob_rule, add_rule, await_rules_changed, setup_rule_projects, wire_input};
use crate::ws_client::*;
use kas_protocol::RuleIssueKind;

#[tokio::test]
async fn foreign_rule_is_not_found() {
    let mut env = setup_rule_projects().await;
    let home_rule = add_rule(&mut env.socket, &env.home, "Keep home rule").await;
    send_request(
        &mut env.socket,
        RequestId(7),
        Command::GetRule {
            project_id: env.away.clone(),
            rule_id: home_rule.record_id,
        },
    )
    .await;
    match expect_success(&mut env.socket, RequestId(7)).await {
        Outcome::Success { output } => panic!("foreign rule resolved: {output:?}"),
        Outcome::Failure { error } => {
            assert_eq!(error.code, ErrorCode::NotFound, "{}", error.message);
        }
    }
}

#[tokio::test]
async fn stale_conflicts_and_duplicate_check() {
    let mut env = setup_rule_projects().await;
    add_rule(&mut env.socket, &env.home, "Use squash merges").await;
    add_rule(&mut env.socket, &env.home, "Never use squash merges").await;
    add_glob_rule(&mut env.socket, &env.home).await;
    send_request(
        &mut env.socket,
        RequestId(14),
        Command::ListRuleConflicts {
            project_id: env.home.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::RuleConflicts { pairs },
    } = expect_success(&mut env.socket, RequestId(14)).await
    else {
        panic!("expected RuleConflicts");
    };
    assert!(!pairs.is_empty(), "{pairs:?}");
    send_request(
        &mut env.socket,
        RequestId(15),
        Command::ListStaleRules {
            project_id: env.home.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::StaleRules { rules },
    } = expect_success(&mut env.socket, RequestId(15)).await
    else {
        panic!("expected StaleRules");
    };
    assert!(!rules.is_empty(), "{rules:?}");
    send_request(
        &mut env.socket,
        RequestId(16),
        Command::CheckRule {
            project_id: env.home.clone(),
            input: wire_input("Use squash merges please"),
            exclude: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::RuleIssues { issues },
    } = expect_success(&mut env.socket, RequestId(16)).await
    else {
        panic!("expected RuleIssues");
    };
    assert!(
        issues
            .iter()
            .any(|issue| issue.kind == RuleIssueKind::Duplicate),
        "{issues:?}"
    );
}

#[tokio::test]
async fn rules_changed_arrives_after_a_mutation() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let project = create_project(
        &mut ws,
        "Rules Ev",
        git.path().to_string_lossy().into_owned(),
    )
    .await;
    send_request(
        &mut ws,
        RequestId(20),
        Command::AddRule {
            project_id: project.clone(),
            input: wire_input("Use squash merges"),
        },
    )
    .await;
    await_rules_changed(&mut ws, &project).await;
}
