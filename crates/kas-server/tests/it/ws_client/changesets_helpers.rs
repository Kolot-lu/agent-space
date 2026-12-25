//! Shared helpers for changeset `/ui` tests.

use super::*;
use kas_domain::{RepoFindings, StackItem, StackKind};
use kas_protocol::{
    ChangeKindDto, Command, CommandOutput, EnvImportItemDto, Outcome, Project, RepoId, RequestId,
};
use std::path::{Path, PathBuf};

pub(crate) fn changeset_out(outcome: Outcome) -> kas_protocol::ChangesetDto {
    let Outcome::Success {
        output: CommandOutput::Changeset { changeset },
    } = outcome
    else {
        panic!("expected Changeset");
    };
    changeset
}

pub(crate) async fn listed_project(
    ws: &mut kas_server::testing::WsStream,
    id: RequestId,
) -> Project {
    send_request(ws, id, Command::ListProjects).await;
    let Outcome::Success {
        output: CommandOutput::Projects { projects },
    } = expect_success(ws, id).await
    else {
        panic!("expected Projects");
    };
    projects.into_iter().next().expect("project")
}

pub(crate) fn import_item(repo: RepoId) -> ChangeKindDto {
    ChangeKindDto::ImportSecrets {
        repo,
        relative: String::from(".env"),
        env: String::from("default"),
        items: vec![EnvImportItemDto {
            name: String::from("API_KEY"),
            description: String::from("vault token"),
        }],
        delete_source: false,
    }
}

/// A user-authored item with undo data: clears the `backend` role override.
pub(crate) fn role_item() -> ChangeKindDto {
    ChangeKindDto::SetRoleModel {
        role: String::from("backend"),
        choice: None,
    }
}

/// Fails the test unless request `id` failed with `code`.
pub(crate) async fn expect_failure_code(
    ws: &mut kas_server::testing::WsStream,
    id: RequestId,
    code: kas_protocol::ErrorCode,
) {
    loop {
        match recv_server(ws).await {
            ServerMessage::Event { .. } => {}
            ServerMessage::Response {
                id: got,
                outcome: Outcome::Failure { error },
            } if got == id => {
                assert_eq!(error.code, code, "{}", error.message);
                return;
            }
            other => panic!("expected failure, got {other:?}"),
        }
    }
}

pub(crate) fn findings_with_env(root: &Path) -> RepoFindings {
    let env_file = kas_domain::EnvFileFound {
        empty_keys: Vec::new(),
        skipped_lines: 0,
        offered: false,
        skip_reason: None,
        keys: ["API_KEY"].into_iter().map(str::to_owned).collect(),
        example: false,
        env: String::from("default"),
        path: PathBuf::from(".env"),
    };
    RepoFindings {
        icons: Vec::new(),
        truncated: false,
        commands: Vec::new(),
        plan_files: Vec::new(),
        skills: Vec::new(),
        mcp_configs: Vec::new(),
        env_files: vec![env_file],
        rule_files: Vec::new(),
        stack: vec![StackItem {
            name: Some(String::from("app")),
            manifest: PathBuf::from("Cargo.toml"),
            kind: StackKind::Rust,
        }],
        git: None,
        root: root.to_path_buf(),
    }
}
