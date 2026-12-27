//! Compose helpers for the usage daemon E2E.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{Agent, AgentKind, AgentStatus, Command, CommandOutput, ProjectId, RequestId};
use serde_json::json;
use std::time::Duration;

const UI_TOKEN: &str = "ui-token";

pub(super) struct Boot {
    pub _data: tempfile::TempDir,
    pub _git: tempfile::TempDir,
    pub relay: crate::common::RelayServer,
    pub ui: crate::common::SeenUi,
    pub project: ProjectId,
    pub token: String,
    pub req: u32,
}

pub(super) async fn boot() -> Boot {
    let data = tempfile::tempdir().expect("data");
    let git = crate::common::make_git_dir();
    let script = data.path().join("script.json");
    write_usage_script(&script);
    let options = crate::common::compose_options_with_script(
        data.path().to_path_buf(),
        UI_TOKEN,
        Some(script),
    );
    let relay = crate::common::start_relay_with(options).await;
    let mut ui = crate::common::SeenUi::connect(relay.addr, UI_TOKEN).await;
    let (project, token) = ui
        .open_demo_project(&git.path().to_string_lossy(), "usage-e2e")
        .await;
    Boot {
        _data: data,
        _git: git,
        relay,
        ui,
        project,
        token,
        req: 3,
    }
}

fn write_usage_script(path: &std::path::Path) {
    let billed = json!({
        "on_prompt_contains": "usage-turn",
        "usage": { "input": 40, "output": 10, "cache_read": 0, "cache_write": 0 },
        "updates": [
            {"type": "assistant_text", "text": "billed"},
            {"type": "turn_finished", "stop_reason": "end_turn"},
        ],
    });
    crate::common::write_script(
        path,
        &json!({
            "session_id": "fake-usage",
            "turns": [
                {
                    "on_prompt_contains": "You coordinate coding agents",
                    "updates": [
                        {"type": "echo_mcp_token"},
                        {"type": "assistant_text", "text": "ack usage-e2e"},
                        {"type": "turn_finished", "stop_reason": "end_turn"},
                    ],
                },
                billed,
                {
                    "on_prompt_contains": "usage-turn",
                    "usage": { "input": 40, "output": 10, "cache_read": 0, "cache_write": 0 },
                    "updates": [
                        {"type": "assistant_text", "text": "billed-2"},
                        {"type": "turn_finished", "stop_reason": "end_turn"},
                    ],
                },
            ],
        }),
    );
}

impl Boot {
    pub(super) fn next_req(&mut self) -> u32 {
        let id = self.req;
        self.req += 1;
        id
    }

    pub(super) async fn spawn_worker(&mut self, name: &str) -> Agent {
        let id = self.next_req();
        match self
            .ui
            .request(
                id,
                Command::SpawnAgent {
                    project: self.project.clone(),
                    agent: crate::common::relay_agent(name, AgentKind::Worker),
                },
            )
            .await
        {
            CommandOutput::Agent { agent } => agent,
            other => panic!("expected Agent, got {other:?}"),
        }
    }

    pub(super) async fn create_and_assign(&mut self, worker: &Agent) -> String {
        let created = crate::common::call_tool_ok(
            self.relay.mcp_router.clone(),
            &self.token,
            "create_task",
            &json!({ "title": "Ship", "role": "core" }),
        )
        .await;
        let task = crate::common::field_after(&created, "id");
        let _ = crate::common::call_tool_ok(
            self.relay.mcp_router.clone(),
            &self.token,
            "assign_task",
            &json!({ "task": task, "agent": worker.id.to_string() }),
        )
        .await;
        let _ = crate::common::call_tool_ok(
            self.relay.mcp_router.clone(),
            &self.token,
            "update_task",
            &json!({ "task": task, "command": "start" }),
        )
        .await;
        task
    }

    pub(super) async fn send_usage_turn(&mut self, worker: &Agent) {
        let id = self.next_req();
        crate::common::send_input_done(
            &mut self.ui.ws,
            worker,
            "usage-turn",
            RequestId(id),
            &mut self.ui.backlog,
        )
        .await;
    }

    pub(super) async fn wait_idle(&mut self, worker: &Agent) {
        self.wait_status(worker, |status| matches!(status, AgentStatus::Idle))
            .await;
    }

    pub(super) async fn wait_paused(&mut self, worker: &Agent) {
        self.wait_status(worker, |status| {
            matches!(status, AgentStatus::Paused | AgentStatus::Pausing)
        })
        .await;
    }

    async fn wait_status(&mut self, worker: &Agent, ok: impl Fn(&AgentStatus) -> bool) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        while tokio::time::Instant::now() < deadline {
            let id = self.next_req();
            match self
                .ui
                .request(
                    id,
                    Command::ListAgents {
                        project: self.project.clone(),
                        include_removed: false,
                    },
                )
                .await
            {
                CommandOutput::Agents { agents } => {
                    if agents
                        .iter()
                        .any(|agent| agent.id == worker.id && ok(&agent.status))
                    {
                        return;
                    }
                }
                other => panic!("expected Agents, got {other:?}"),
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("timed out waiting for agent status");
    }
}
