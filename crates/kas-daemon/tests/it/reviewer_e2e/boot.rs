//! Scripted daemon session for the reviewer E2E.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{Agent, AgentKind, AgentStatus, Command, CommandOutput, ModelChoice, RequestId};
use serde_json::json;
use std::time::Duration;

const TOKEN: &str = "ui-token";

pub(super) struct Session {
    pub keep_data: tempfile::TempDir,
    pub keep_git: tempfile::TempDir,
    pub server: crate::common::RelayServer,
    pub screen: crate::common::SeenUi,
    pub project_id: kas_protocol::ProjectId,
    pub coord: String,
    next_id: u32,
}

pub(super) async fn start() -> Session {
    let keep_data = tempfile::tempdir().expect("data");
    let keep_git = crate::common::make_git_dir();
    let script = keep_data.path().join("reviewer-script.json");
    write_script(&script);
    let server =
        crate::common::start_relay_server(keep_data.path().to_path_buf(), TOKEN, script).await;
    let mut screen = crate::common::SeenUi::connect(server.addr, TOKEN).await;
    let (project_id, coord) = screen
        .open_demo_project(&keep_git.path().to_string_lossy(), "reviewer-e2e")
        .await;
    match screen
        .request(
            3,
            Command::SetReviewerPolicy {
                project: project_id.clone(),
                enabled: true,
                choice: Some(ModelChoice {
                    provider: "fake".into(),
                    model: "fake-model".into(),
                    reasoning_effort: None,
                }),
            },
        )
        .await
    {
        CommandOutput::Done => {}
        other => panic!("expected Done, got {other:?}"),
    }
    Session {
        keep_data,
        keep_git,
        server,
        screen,
        project_id,
        coord,
        next_id: 4,
    }
}

fn write_script(path: &std::path::Path) {
    let echo = json!([
        {"type": "echo_mcp_token"},
        {"type": "turn_finished", "stop_reason": "end_turn"},
    ]);
    crate::common::write_script(
        path,
        &json!({
            "session_id": "fake-reviewer",
            "turns": [
                {"on_prompt_contains": "You coordinate coding agents", "updates": echo.clone()},
                {"on_prompt_contains": "echo-mcp-token", "updates": echo.clone()},
                {
                    "on_prompt_contains": "You review one completed task",
                    "updates": [{"type": "turn_finished", "stop_reason": "end_turn"}],
                },
                {"on_prompt_contains": "echo-mcp-token", "updates": echo},
            ],
        }),
    );
}

impl Session {
    fn take_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(super) async fn spawn_hand(&mut self) -> Agent {
        let spawn = Command::SpawnAgent {
            project: self.project_id.clone(),
            agent: crate::common::relay_agent("hand", AgentKind::Worker),
        };
        let id = self.take_id();
        match self.screen.request(id, spawn).await {
            CommandOutput::Agent { agent } => agent,
            other => panic!("expected Agent, got {other:?}"),
        }
    }

    pub(super) async fn finish_task(&mut self, worker: &Agent) {
        let id = self.take_id();
        let worker_token = crate::common::echo_mcp_token(
            &mut self.screen.ws,
            RequestId(id),
            &worker.id,
            &mut self.screen.backlog,
        )
        .await;
        let created = tool(
            &self.server,
            &self.coord,
            "create_task",
            json!({ "title": "Ship", "role": "core" }),
        )
        .await;
        let task = crate::common::field_after(&created, "id");
        tool(
            &self.server,
            &self.coord,
            "assign_task",
            json!({ "task": task, "agent": worker.id.to_string() }),
        )
        .await;
        tool(
            &self.server,
            &self.coord,
            "update_task",
            json!({ "task": task, "command": "start" }),
        )
        .await;
        tool(
            &self.server,
            &worker_token,
            "complete_task",
            json!({ "summary": "done" }),
        )
        .await;
    }

    pub(super) async fn echo_token(&mut self, agent: &Agent) -> String {
        let id = self.take_id();
        crate::common::echo_mcp_token(
            &mut self.screen.ws,
            RequestId(id),
            &agent.id,
            &mut self.screen.backlog,
        )
        .await
    }

    pub(super) async fn idle_reviewer(&mut self) -> Agent {
        let until = tokio::time::Instant::now() + Duration::from_secs(20);
        while tokio::time::Instant::now() < until {
            let id = self.take_id();
            match self
                .screen
                .request(
                    id,
                    Command::ListAgents {
                        project: self.project_id.clone(),
                        include_removed: false,
                    },
                )
                .await
            {
                CommandOutput::Agents { agents } => {
                    if let Some(found) = agents.into_iter().find(is_idle_reviewer) {
                        return found;
                    }
                }
                other => panic!("expected Agents, got {other:?}"),
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("reviewer agent was not spawned");
    }
}

fn is_idle_reviewer(agent: &Agent) -> bool {
    agent.role == "reviewer"
        && agent.kind == AgentKind::Worker
        && matches!(agent.status, AgentStatus::Idle)
}

async fn tool(
    server: &crate::common::RelayServer,
    token: &str,
    name: &str,
    arguments: serde_json::Value,
) -> String {
    crate::common::call_tool_ok(server.mcp_router.clone(), token, name, &arguments).await
}
