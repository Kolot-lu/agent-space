//! `/ui` `set_rule_checks` round trip through `GetRule` and `ListRules`.

use super::{add_rule, get_rule, list_rules, setup_rule_projects};
use crate::ws_client::*;
use kas_protocol::{CheckKind, RuleCheck};

#[tokio::test]
async fn set_rule_checks_shows_on_get_and_list() {
    let mut env = setup_rule_projects().await;
    let added = add_rule(&mut env.socket, &env.home, "Tests must pass").await;
    send_request(
        &mut env.socket,
        RequestId(21),
        Command::SetRuleChecks {
            project_id: env.home.clone(),
            rule_id: added.record_id.clone(),
            checks: vec![RuleCheck {
                kind: CheckKind::Daemon,
                reference: "tests_pass".into(),
            }],
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rule { rule, .. },
    } = expect_success(&mut env.socket, RequestId(21)).await
    else {
        panic!("expected SetRuleChecks");
    };
    assert_eq!(rule.enforced_by.len(), 1);
    assert_eq!(rule.enforced_by[0].reference, "tests_pass");
    let (loaded, _) = get_rule(&mut env.socket, &env.home, &added.record_id, RequestId(22)).await;
    assert_eq!(loaded.enforced_by, rule.enforced_by);
    let listed = list_rules(&mut env.socket, &env.home, RequestId(23)).await;
    let row = listed
        .iter()
        .find(|item| item.record_id == added.record_id)
        .expect("listed");
    assert_eq!(row.enforced_by, rule.enforced_by);
}
