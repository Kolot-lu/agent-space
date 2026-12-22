//! Wire-format tests: forge commands, outputs and event.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn forge_commands_round_trip() {
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(40),
            command: Command::GetForge {
                project: ProjectId::new("p1"),
            },
        },
        json!({ "type": "request", "id": 40, "command": { "type": "get_forge", "project": "p1" } }),
    );
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(41),
            command: Command::SetForge {
                project: ProjectId::new("p1"),
                settings: sample_settings(),
            },
        },
        json!({
            "type": "request",
            "id": 41,
            "command": { "type": "set_forge", "project": "p1", "settings": sample_settings_json() }
        }),
    );
    for (id, command, name) in [
        (
            42,
            Command::VerifyForge {
                project: ProjectId::new("p1"),
            },
            "verify_forge",
        ),
        (
            43,
            Command::DisconnectForge {
                project: ProjectId::new("p1"),
            },
            "disconnect_forge",
        ),
        (
            44,
            Command::SyncForgeNow {
                project: ProjectId::new("p1"),
            },
            "sync_forge_now",
        ),
    ] {
        assert_wire(
            &ClientMessage::Request {
                id: RequestId(id),
                command,
            },
            json!({ "type": "request", "id": id, "command": { "type": name, "project": "p1" } }),
        );
    }
}

#[test]
fn forge_outputs_and_event_shapes() {
    let view = ForgeViewDto {
        settings: sample_settings(),
        repos: vec![
            ForgeRepoDto {
                repo: RepoId::new("r1"),
                repo_name: "backend".into(),
                slug: Some("acme/shop-api".into()),
                mapped_from: Some(ForgeMappedFrom::Override),
            },
            ForgeRepoDto {
                repo: RepoId::new("r2"),
                repo_name: "docs".into(),
                slug: None,
                mapped_from: None,
            },
        ],
        links: vec![sample_link()],
    };
    assert_wire(
        &CommandOutput::Forge { view },
        json!({
            "type": "forge",
            "view": {
                "settings": sample_settings_json(),
                "repos": [
                    { "repo": "r1", "repo_name": "backend", "slug": "acme/shop-api", "mapped_from": "override" },
                    { "repo": "r2", "repo_name": "docs" }
                ],
                "links": [sample_link_json()]
            }
        }),
    );
    assert_wire(
        &CommandOutput::ForgeAccount {
            account: ForgeAccountDto {
                login: "octo-user".into(),
                scopes: vec!["repo".into(), "workflow".into()],
            },
        },
        json!({
            "type": "forge_account",
            "account": { "login": "octo-user", "scopes": ["repo", "workflow"] }
        }),
    );
    assert_wire(
        &ServerMessage::Event {
            event: Event::ForgeChanged {
                project: ProjectId::new("p1"),
                link: sample_link(),
            },
        },
        json!({
            "type": "event",
            "event": { "type": "forge_changed", "project": "p1", "link": sample_link_json() }
        }),
    );
}

#[test]
fn forge_settings_carry_the_secret_id_and_no_token_field() {
    let json = serde_json::to_string(&sample_settings()).unwrap();
    assert!(json.contains("\"token\":\"s1\""), "{json}");
    assert!(!json.contains("secret_value"), "{json}");
}

fn sample_settings() -> ForgeSettingsDto {
    ForgeSettingsDto {
        connection: Some(ForgeConnectionDto {
            kind: ForgeKindDto::GitLab,
            api_base: "https://gitlab.example.com/api/v4".into(),
            token: SecretId::new("s1"),
            account: Some("octo-user".into()),
        }),
        repos: vec![ForgeRepoMapDto {
            repo: RepoId::new("r1"),
            slug: "acme/shop-api".into(),
        }],
        import_label: Some("kas".into()),
        pr_on_approve: true,
        comments_to_fix_tasks: true,
        merge: ForgeMergeOptionsDto {
            require_ci_green: false,
            delete_branch_after_merge: true,
        },
    }
}

fn sample_settings_json() -> serde_json::Value {
    json!({
        "connection": {
            "kind": "gitlab",
            "api_base": "https://gitlab.example.com/api/v4",
            "token": "s1",
            "account": "octo-user"
        },
        "repos": [{ "repo": "r1", "slug": "acme/shop-api" }],
        "import_label": "kas",
        "pr_on_approve": true,
        "comments_to_fix_tasks": true,
        "merge": { "require_ci_green": false, "delete_branch_after_merge": true }
    })
}

fn sample_link() -> ForgeLinkDto {
    ForgeLinkDto {
        id: ForgeLinkId::new("l1"),
        project: ProjectId::new("p1"),
        task: TaskId::new("t1"),
        repo: RepoId::new("r1"),
        kind: ForgeLinkKindDto::PullRequest {
            branch: "kas/w/search".into(),
            head_sha: "abc123".into(),
        },
        number: 42,
        url: "https://github.com/acme/shop-api/pull/42".into(),
        state: ForgePrState::Open,
        ci: ForgeCiDto::Failure {
            checks: vec!["unit".into()],
        },
        blocked: Some("review required".into()),
        synced_at: UnixMillis(1_700_000_000_000),
    }
}

fn sample_link_json() -> serde_json::Value {
    json!({
        "id": "l1",
        "project": "p1",
        "task": "t1",
        "repo": "r1",
        "kind": { "type": "pull_request", "branch": "kas/w/search", "head_sha": "abc123" },
        "number": 42,
        "url": "https://github.com/acme/shop-api/pull/42",
        "state": "open",
        "ci": { "type": "failure", "checks": ["unit"] },
        "blocked": "review required",
        "synced_at": 1_700_000_000_000_i64
    })
}
