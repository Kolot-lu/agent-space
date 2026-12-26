//! Wire-format tests: git setup commands and DTO.

#![allow(clippy::unwrap_used)]

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

fn request(id: u32, command: Command, expected: &serde_json::Value) {
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(id),
            command,
        },
        json!({ "type": "request", "id": id, "command": expected }),
    );
}

#[test]
fn git_commands_shapes() {
    request(1, Command::GetGitSetup, &json!({ "type": "get_git_setup" }));
    request(2, Command::InstallGit, &json!({ "type": "install_git" }));
    request(
        3,
        Command::SetGitIdentity {
            name: "Dev".into(),
            email: "dev@example.com".into(),
        },
        &json!({ "type": "set_git_identity", "name": "Dev", "email": "dev@example.com" }),
    );
}

#[test]
fn git_setup_output_shapes() {
    let ready = GitSetupDto {
        installed: true,
        version: Some("2.45.0".into()),
        name: Some("Dev".into()),
        email: Some("dev@example.com".into()),
        install: GitInstallDto::Installer,
    };
    assert_wire(
        &ServerMessage::Response {
            id: RequestId(4),
            outcome: Outcome::Success {
                output: CommandOutput::GitSetup { setup: ready },
            },
        },
        json!({
            "type": "response",
            "id": 4,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "git_setup",
                    "setup": {
                        "installed": true,
                        "version": "2.45.0",
                        "name": "Dev",
                        "email": "dev@example.com",
                        "install": { "kind": "installer" }
                    }
                }
            }
        }),
    );
    let linux = GitSetupDto {
        installed: false,
        version: None,
        name: None,
        email: None,
        install: GitInstallDto::Command {
            text: "sudo apt install git".into(),
        },
    };
    assert_wire(
        &linux,
        json!({
            "installed": false,
            "install": { "kind": "command", "text": "sudo apt install git" }
        }),
    );
    assert_wire(&GitInstallDto::Winget, json!({ "kind": "winget" }));
}
