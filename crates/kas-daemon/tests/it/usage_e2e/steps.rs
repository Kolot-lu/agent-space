//! Command and assertion helpers for the usage daemon E2E.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{
    AgentKind, BudgetInputDto, BudgetPeriodDto, BudgetScopeDto, Command, CommandOutput, Outcome,
    RequestId, ServerMessage, UsageGroupDto, UsageSummaryDto, UsageWindowDto,
};
use serde_json::json;

use super::boot::Boot;

impl Boot {
    pub(super) async fn summary(&mut self, group: UsageGroupDto) -> UsageSummaryDto {
        let id = self.next_req();
        match self
            .ui
            .request(
                id,
                Command::GetUsageSummary {
                    project: Some(self.project.clone()),
                    window: UsageWindowDto::Today,
                    group,
                },
            )
            .await
        {
            CommandOutput::UsageSummary { summary } => summary,
            other => panic!("expected UsageSummary, got {other:?}"),
        }
    }

    pub(super) async fn save_task_budget(&mut self, task: &str, max_tokens: u64) {
        self.save_budget(BudgetInputDto {
            id: None,
            scope: BudgetScopeDto::Task {
                task: kas_protocol::TaskId::new(task),
            },
            period: BudgetPeriodDto::Total,
            max_tokens,
        })
        .await;
    }

    pub(super) async fn save_role_budget(&mut self, max_tokens: u64) {
        self.save_budget(BudgetInputDto {
            id: None,
            scope: BudgetScopeDto::Role {
                project: self.project.clone(),
                role: "core".into(),
            },
            period: BudgetPeriodDto::Total,
            max_tokens,
        })
        .await;
    }

    async fn save_budget(&mut self, input: BudgetInputDto) {
        let id = self.next_req();
        match self.ui.request(id, Command::SaveBudget { input }).await {
            CommandOutput::Budget { .. } => {}
            other => panic!("expected Budget, got {other:?}"),
        }
    }

    pub(super) async fn assert_budget_announced(&mut self) {
        // The pause, the event frame and the feed line land independently.
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if self.budget_announced().await {
                return;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "budget never announced, seen {:?}",
                self.ui.seen
            );
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }

    async fn budget_announced(&mut self) -> bool {
        let id = self.next_req();
        let output = self
            .ui
            .request(
                id,
                Command::ListFeed {
                    project: self.project.clone(),
                    before: None,
                    limit: Some(50),
                },
            )
            .await;
        let CommandOutput::Feed { entries } = output else {
            panic!("expected Feed, got {output:?}");
        };
        let event_seen = self
            .ui
            .seen
            .iter()
            .any(|frame| frame.contains("\"type\":\"usage_budget\""));
        event_seen
            && entries
                .iter()
                .any(|entry| entry.text.contains("token budget"))
    }

    pub(super) async fn assert_spawn_refused(&mut self) {
        let id = self.next_req();
        kas_server::testing::send_request(
            &mut self.ui.ws,
            RequestId(id),
            Command::SpawnAgent {
                project: self.project.clone(),
                agent: crate::common::relay_agent("other", AgentKind::Worker),
            },
        )
        .await;
        loop {
            match kas_server::testing::recv_server(&mut self.ui.ws).await {
                ServerMessage::Response {
                    id: rid,
                    outcome: Outcome::Failure { error },
                } if rid == RequestId(id) => {
                    assert!(
                        error.message.contains("token budget") || error.message.contains("budget"),
                        "{error:?}"
                    );
                    return;
                }
                ServerMessage::Event { .. } => {}
                ServerMessage::Response {
                    id: rid,
                    outcome: Outcome::Success { output },
                } if rid == RequestId(id) => {
                    panic!("spawn should have been refused, got {output:?}");
                }
                other => self.ui.backlog.push_back(other),
            }
        }
    }

    pub(super) async fn assert_mcp_get_usage(&self) {
        let text = crate::common::call_tool_ok(
            self.relay.mcp_router.clone(),
            &self.token,
            "get_usage",
            &json!({}),
        )
        .await;
        assert!(text.contains("total:"), "{text}");
        assert!(
            text.contains("role core") || text.contains("budget"),
            "{text}"
        );
    }
}
