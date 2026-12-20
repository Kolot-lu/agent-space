//! Two-project daemon fixture for the isolation suite.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::fixture::{blank_side, write_isolation_script};
use super::run::Role;
use super::seed::seed_world;
use crate::common::{
    call_tool, connect_relay, field_after, list_agents, relay_agent, request_output,
    send_and_capture_echo,
};
use kas_protocol::{Agent, AgentKind, Command, CommandOutput, ProjectId, RequestId, ServerMessage};
use serde_json::{Value, json};
use std::collections::VecDeque;

const UI_TOKEN: &str = "ui-token";
const USER_TEXT: &str = "build the feature";

/// One project with coordinator, worker and their MCP tokens.
pub(crate) struct Side {
    pub git: tempfile::TempDir,
    pub project: ProjectId,
    pub root: String,
    pub repo: String,
    pub coord: Agent,
    pub worker: Agent,
    pub coord_token: String,
    pub worker_token: String,
}

/// Live daemon with projects A and B and B's seeded entities.
pub(crate) struct World {
    pub data: tempfile::TempDir,
    pub relay: crate::common::RelayServer,
    pub ws: kas_server::testing::WsStream,
    pub backlog: VecDeque<ServerMessage>,
    pub req: u32,
    pub a: Side,
    pub b: Side,
    pub a_task: String,
    pub a_node: String,
    pub a_question: String,
    pub task: String,
    pub message: String,
    pub question: String,
    pub permission: String,
    pub running: String,
    pub queued: String,
    pub secret: String,
    pub attachment: String,
    pub node: String,
    pub phase: String,
    pub rule: String,
    pub record: String,
    pub changeset: String,
    pub findings: String,
}

impl World {
    /// Boots one daemon, two projects, and B's seed data.
    pub(crate) async fn boot() -> Self {
        let data = tempfile::tempdir().expect("data dir");
        let script = write_isolation_script(data.path());
        let (relay, ws) = connect_relay(data.path().to_path_buf(), UI_TOKEN, script).await;
        let mut world = Self::empty(data, relay, ws);
        world.a = world.open_side("alpha").await;
        world.b = world.open_side("beta").await;
        seed_world(&mut world).await;
        world.keep_dirs();
        world
    }

    fn keep_dirs(&self) {
        let _ = self.data.path();
        let _ = self.a.git.path();
        let _ = self.b.git.path();
    }

    fn empty(
        data: tempfile::TempDir,
        relay: crate::common::RelayServer,
        ws: kas_server::testing::WsStream,
    ) -> Self {
        Self {
            data,
            relay,
            ws,
            backlog: VecDeque::new(),
            req: 10,
            a: blank_side(),
            b: blank_side(),
            a_task: String::new(),
            a_node: String::new(),
            a_question: String::new(),
            task: String::new(),
            message: String::new(),
            question: String::new(),
            permission: String::new(),
            running: String::new(),
            queued: String::new(),
            secret: String::new(),
            attachment: String::new(),
            node: String::new(),
            phase: String::new(),
            rule: String::new(),
            record: String::new(),
            changeset: String::new(),
            findings: String::new(),
        }
    }

    /// MCP bearer for the given A-side role.
    pub(crate) fn token(&self, role: Role) -> &str {
        match role {
            Role::Coord => &self.a.coord_token,
            Role::Worker => &self.a.worker_token,
        }
    }

    pub(crate) fn next_req(&mut self) -> RequestId {
        self.req += 1;
        RequestId(self.req)
    }

    /// Sends one UI command and returns its payload.
    pub(crate) async fn ui(&mut self, command: Command) -> CommandOutput {
        let id = self.next_req();
        request_output(&mut self.ws, id, command, &mut self.backlog).await
    }

    /// Calls an MCP tool as the given bearer and returns the success text.
    pub(crate) async fn mcp_ok(&self, token: &str, name: &str, args: Value) -> String {
        crate::common::call_tool_ok(self.relay.mcp_router.clone(), token, name, &args).await
    }

    async fn open_side(&mut self, name: &str) -> Side {
        let git = crate::common::make_git_dir();
        let path = git.path().to_string_lossy().into_owned();
        let project = self.create_project(name, &path).await;
        let (root, repo) = self.project_paths(&project).await;
        let (coord_token, coord) = self.start_coord(&project).await;
        let worker = self.spawn_worker(&project).await;
        let worker_token = self.echo_worker(&worker).await;
        Side {
            git,
            project,
            root,
            repo,
            coord,
            worker,
            coord_token,
            worker_token,
        }
    }

    async fn create_project(&mut self, name: &str, path: &str) -> ProjectId {
        match self
            .ui(Command::CreateProject {
                name: name.to_owned(),
                path: path.to_owned(),
                description: None,
                icon: None,
            })
            .await
        {
            CommandOutput::Project { project } => project.id,
            other => panic!("expected Project, got {other:?}"),
        }
    }

    async fn project_paths(&mut self, project: &ProjectId) -> (String, String) {
        match self.ui(Command::ListProjects).await {
            CommandOutput::Projects { projects } => {
                let found = projects
                    .into_iter()
                    .find(|item| item.id == *project)
                    .expect("project listed");
                let repo = found.repos.first().expect("repo").id.as_str().to_owned();
                (found.root, repo)
            }
            other => panic!("expected Projects, got {other:?}"),
        }
    }

    async fn start_coord(&mut self, project: &ProjectId) -> (String, Agent) {
        let id = self.next_req();
        let token = send_and_capture_echo(
            &mut self.ws,
            id,
            Command::SendToCoordinator {
                project: project.clone(),
                text: USER_TEXT.into(),
                permission_mode: None,
            },
            None,
            &mut self.backlog,
        )
        .await;
        let list_id = self.next_req();
        let agents = list_agents(&mut self.ws, project, list_id, &mut self.backlog).await;
        let coord = agents
            .into_iter()
            .find(|agent| agent.kind == AgentKind::Coordinator)
            .expect("coordinator");
        (token, coord)
    }

    async fn spawn_worker(&mut self, project: &ProjectId) -> Agent {
        match self
            .ui(Command::SpawnAgent {
                project: project.clone(),
                agent: relay_agent("worker", AgentKind::Worker),
            })
            .await
        {
            CommandOutput::Agent { agent } => agent,
            other => panic!("expected Agent, got {other:?}"),
        }
    }

    async fn echo_worker(&mut self, worker: &Agent) -> String {
        let id = self.next_req();
        send_and_capture_echo(
            &mut self.ws,
            id,
            Command::SendInput {
                agent: worker.id.clone(),
                text: "echo-mcp-token".into(),
                attachments: Vec::new(),
            },
            Some(&worker.id),
            &mut self.backlog,
        )
        .await
    }

    /// Kills B's heavy runs so the suite leaves no sleep processes.
    pub(crate) async fn stop_heavy(&mut self) {
        let token = self.b.coord_token.clone();
        for id in [self.running.clone(), self.queued.clone()] {
            if id.is_empty() {
                continue;
            }
            let _ = call_tool(
                self.relay.mcp_router.clone(),
                &token,
                "cancel_command",
                &json!({"id": id}),
            )
            .await;
            let _ = call_tool(
                self.relay.mcp_router.clone(),
                &token,
                "kill_command",
                &json!({"id": id}),
            )
            .await;
        }
    }
}

/// Parses `id=` from a create/run tool line.
pub(crate) fn parse_id(text: &str) -> String {
    field_after(text, "id")
}
