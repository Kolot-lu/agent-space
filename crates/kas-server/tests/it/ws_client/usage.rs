//! `/ui` usage summary and standing-budget commands on fakes.

use super::*;
use kas_protocol::{
    BudgetInputDto, BudgetPeriodDto, BudgetScopeDto, Command, CommandOutput, ErrorCode, Outcome,
    RequestId, UsageGroupDto, UsageWindowDto,
};

const FOREIGN: &str = "00000000-0000-0000-0000-000000000099";

#[tokio::test]
async fn usage_commands_round_trip_on_fakes() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("usage-crud").await;
    let project = agent.project_id.clone();

    send_request(
        &mut ws,
        RequestId(501),
        Command::GetUsageSummary {
            project: Some(project.clone()),
            window: UsageWindowDto::Today,
            group: UsageGroupDto::Role,
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(501)).await {
        Outcome::Success {
            output: CommandOutput::UsageSummary { summary },
        } => {
            assert_eq!(summary.today, 0);
            let encoded = serde_json::to_string(&summary).expect("json");
            assert!(!encoded.to_ascii_lowercase().contains("cost"));
            assert!(!encoded.contains('$'));
        }
        other => panic!("expected UsageSummary, got {other:?}"),
    }

    send_request(
        &mut ws,
        RequestId(502),
        Command::SaveBudget {
            input: BudgetInputDto {
                id: None,
                scope: BudgetScopeDto::Project {
                    project: project.clone(),
                },
                period: BudgetPeriodDto::Day,
                max_tokens: 1000,
            },
        },
    )
    .await;
    let saved = match expect_success(&mut ws, RequestId(502)).await {
        Outcome::Success {
            output: CommandOutput::Budget { budget },
        } => budget,
        other => panic!("expected Budget, got {other:?}"),
    };
    assert_eq!(saved.max_tokens, 1000);

    send_request(
        &mut ws,
        RequestId(503),
        Command::ListBudgets {
            project: Some(project),
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(503)).await {
        Outcome::Success {
            output: CommandOutput::Budgets { statuses },
        } => {
            assert_eq!(statuses.len(), 1);
            assert_eq!(statuses[0].budget.id, saved.id);
        }
        other => panic!("expected Budgets, got {other:?}"),
    }

    send_request(
        &mut ws,
        RequestId(504),
        Command::DeleteBudget { id: saved.id },
    )
    .await;
    match expect_success(&mut ws, RequestId(504)).await {
        Outcome::Success {
            output: CommandOutput::Done,
        } => {}
        other => panic!("expected Done, got {other:?}"),
    }

    send_request(
        &mut ws,
        RequestId(505),
        Command::ListBudgets {
            project: Some(agent.project_id),
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(505)).await {
        Outcome::Success {
            output: CommandOutput::Budgets { statuses },
        } => assert_eq!(statuses, [] as [kas_protocol::BudgetStatusDto; 0]),
        other => panic!("expected Budgets, got {other:?}"),
    }
    let _ = git;
}

#[tokio::test]
async fn foreign_project_usage_is_not_found() {
    let (mut ws, _harness, git, _agent) = connect_with_idle_agent("usage-scope").await;
    send_request(
        &mut ws,
        RequestId(510),
        Command::GetUsageSummary {
            project: Some(kas_protocol::ProjectId::new(FOREIGN)),
            window: UsageWindowDto::Today,
            group: UsageGroupDto::Role,
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success(&mut ws, RequestId(510)).await else {
        panic!("expected failure");
    };
    assert_eq!(error.code, ErrorCode::NotFound);

    send_request(
        &mut ws,
        RequestId(511),
        Command::ListBudgets {
            project: Some(kas_protocol::ProjectId::new(FOREIGN)),
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success(&mut ws, RequestId(511)).await else {
        panic!("expected failure");
    };
    assert_eq!(error.code, ErrorCode::NotFound);
    let _ = git;
}
