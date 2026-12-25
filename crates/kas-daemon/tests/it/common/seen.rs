//! Recorded `/ui` session helpers for leak scans in daemon integration tests.

use kas_protocol::{
    AgentEventKind, ClientMessage, Command, CommandOutput, Event, PROTOCOL_VERSION, ProjectId,
    RequestId, ServerMessage,
};
use kas_server::testing::{connect, recv_server, recv_server_timeout, send_client};
use std::collections::VecDeque;
use std::path::Path;
use std::time::Duration;

/// `/ui` socket plus every JSON frame read from it.
pub(crate) struct SeenUi {
    pub(crate) ws: kas_server::testing::WsStream,
    pub(crate) backlog: VecDeque<ServerMessage>,
    pub(crate) seen: Vec<String>,
}

impl SeenUi {
    /// Connects to `/ui` on `addr` and completes Hello/Welcome, recording frames.
    pub(crate) async fn connect(addr: std::net::SocketAddr, token: &str) -> Self {
        let mut ui = Self {
            ws: connect(&format!("ws://{addr}/ui")).await,
            backlog: VecDeque::new(),
            seen: Vec::new(),
        };
        send_client(
            &mut ui.ws,
            &ClientMessage::Hello {
                protocol_version: PROTOCOL_VERSION,
                token: token.to_owned(),
                client: "kas-daemon-test".into(),
            },
        )
        .await;
        loop {
            let message = recv_server(&mut ui.ws).await;
            ui.seen
                .push(serde_json::to_string(&message).expect("encode frame"));
            if matches!(message, ServerMessage::Welcome { .. }) {
                return ui;
            }
        }
    }

    /// Creates `Demo` at `git_path` and returns the project id plus the coordinator MCP token.
    pub(crate) async fn open_demo_project(
        &mut self,
        git_path: &str,
        marker: &str,
    ) -> (ProjectId, String) {
        let project = self.create_project(1, "Demo", git_path).await;
        let token = self.coordinator_token(2, project.clone(), marker).await;
        (project, token)
    }

    /// Creates a project at `path` and returns its id.
    pub(crate) async fn create_project(&mut self, id: u32, name: &str, path: &str) -> ProjectId {
        match self
            .request(
                id,
                Command::CreateProject {
                    name: name.to_owned(),
                    path: path.to_owned(),
                    description: None,
                    icon: None,
                },
            )
            .await
        {
            CommandOutput::Project { project } => project.id,
            other => panic!("expected Project, got {other:?}"),
        }
    }

    /// Sends `text` to the project coordinator and returns the echoed assistant token.
    pub(crate) async fn coordinator_token(
        &mut self,
        id: u32,
        project: ProjectId,
        text: &str,
    ) -> String {
        match self
            .request(
                id,
                Command::SendToCoordinator {
                    project,
                    text: text.to_owned(),
                    permission_mode: None,
                },
            )
            .await
        {
            CommandOutput::PromptDelivery { .. } => self.capture_assistant_text().await,
            other => panic!("expected PromptDelivery, got {other:?}"),
        }
    }

    /// Sends `command` and records every socket frame until the matching response.
    pub(crate) async fn request(&mut self, id: u32, command: Command) -> CommandOutput {
        crate::common::request_output_seen(
            &mut self.ws,
            RequestId(id),
            command,
            &mut self.backlog,
            &mut self.seen,
        )
        .await
    }

    /// First non-empty assistant text already seen or arriving next (fake MCP token echo).
    pub(crate) async fn capture_assistant_text(&mut self) -> String {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(token) = self.backlog.iter().find_map(assistant_text) {
                return token;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "assistant text echo"
            );
            let Some(message) = recv_server_timeout(&mut self.ws, Duration::from_millis(500)).await
            else {
                continue;
            };
            self.seen
                .push(serde_json::to_string(&message).expect("encode frame"));
            let found = assistant_text(&message);
            self.backlog.push_back(message);
            if let Some(token) = found {
                return token;
            }
        }
    }

    /// Records any frames that arrive within a short quiet window.
    pub(crate) async fn drain_quiet(&mut self) {
        while let Some(message) =
            recv_server_timeout(&mut self.ws, Duration::from_millis(200)).await
        {
            self.seen
                .push(serde_json::to_string(&message).expect("encode frame"));
        }
    }
}

fn assistant_text(message: &ServerMessage) -> Option<String> {
    match message {
        ServerMessage::Event {
            event: Event::AgentEventAppended { event },
        } => match &event.kind {
            AgentEventKind::AssistantText { text } if !text.is_empty() => Some(text.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Writes the mixed-stack onboarding fixture into `root`.
pub(crate) fn plant_onboard_fixture(root: &Path) {
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"demo-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("Cargo.toml");
    std::fs::write(
        root.join("package.json"),
        "{\"name\":\"demo-web\",\"version\":\"0.1.0\"}\n",
    )
    .expect("package.json");
    std::fs::write(
        root.join("CLAUDE.md"),
        "# Rules\n\n## Docs\n\nKeep the public API documented.\n\n## Commits\n\nPrefer small focused commits.\n",
    )
    .expect("CLAUDE.md");
    std::fs::write(
        root.join(".env"),
        "DB_PASSWORD=fake-onboard-db-pass-91\nAPI_TOKEN=fake-onboard-api-token-17\n",
    )
    .expect(".env");
    std::fs::write(root.join(".env.example"), "API_TOKEN=\nDB_PASSWORD=\n").expect(".env.example");
    std::fs::write(root.join("TODO.md"), "# TODO\n\n- [ ] ship onboarding\n").expect("TODO.md");
}

/// True when `haystack` contains none of `needles`.
pub(crate) fn text_omits(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().all(|needle| !haystack.contains(needle))
}

/// SQLite `kas.db` and WAL/SHM sidecars omit every needle.
pub(crate) fn sqlite_omits(data: &Path, needles: &[&str]) {
    let db = data.join("kas.db");
    for suffix in ["", "-wal", "-shm"] {
        let path = std::path::PathBuf::from(format!("{}{suffix}", db.display()));
        if !path.is_file() {
            continue;
        }
        let bytes = std::fs::read(&path).expect("sqlite");
        for needle in needles {
            assert!(
                !bytes
                    .windows(needle.len())
                    .any(|window| window == needle.as_bytes()),
                "value leaked into sqlite sidecar"
            );
        }
    }
}
