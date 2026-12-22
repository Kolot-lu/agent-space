//! `/ui` forge commands, `forge_changed`, project scoping and no token in any output.

use super::*;
use kas_app::ForgeLinkRepo;
use kas_domain::{
    CiState, ForgeLink, ForgeLinkId, ForgeLinkKind, NewForgeLink, PrState,
    ProjectId as DomainProject, RoleName, TaskSpec, TaskTitle,
};
use kas_protocol::{
    ForgeConnectionDto, ForgeKindDto, ForgeMappedFrom, ForgeMergeOptionsDto, ForgeRepoMapDto,
    ForgeSettingsDto, ProjectId, SecretScopeDto, SensitiveString,
};
use std::str::FromStr;
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

const TOKEN: &str = "fake-forge-token-value";

#[tokio::test]
async fn forge_view_connect_override_and_disconnect_round_trip() {
    let (mut ws, harness, project, _git) = start_project().await;
    let view = get_view(&mut ws, &project, 20).await;
    assert!(view.settings.connection.is_none());
    assert_eq!(view.repos.len(), 1);
    assert!(view.repos[0].slug.is_none());

    let secret = create_token(&mut ws, &project).await;
    let repo = view.repos[0].repo.clone();
    let settings = connected_settings(&secret, &repo);
    send_request(
        &mut ws,
        RequestId(22),
        Command::SetForge {
            project: project.clone(),
            settings,
        },
    )
    .await;
    let reply = expect_success(&mut ws, RequestId(22)).await;
    assert_no_token(&reply);
    let Outcome::Success {
        output: CommandOutput::Forge { view },
    } = reply
    else {
        panic!("expected forge view");
    };
    let conn = view.settings.connection.expect("connection");
    assert_eq!(conn.account.as_deref(), Some("octo-user"));
    assert_eq!(view.repos[0].slug.as_deref(), Some("acme/shop-api"));
    assert_eq!(view.repos[0].mapped_from, Some(ForgeMappedFrom::Override));
    assert!(!view.settings.merge.require_ci_green);

    send_request(
        &mut ws,
        RequestId(23),
        Command::VerifyForge {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::ForgeAccount { account },
    } = expect_success(&mut ws, RequestId(23)).await
    else {
        panic!("expected account");
    };
    assert_eq!(account.login, "octo-user");
    assert_eq!(account.scopes, vec!["repo".to_owned()]);

    send_request(
        &mut ws,
        RequestId(24),
        Command::DisconnectForge {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Forge { view },
    } = expect_success(&mut ws, RequestId(24)).await
    else {
        panic!("expected forge view");
    };
    assert!(view.settings.connection.is_none());
    drop(harness);
}

#[tokio::test]
async fn sync_announces_forge_changed_without_a_token() {
    let (mut ws, harness, project, _git) = start_project().await;
    let view = get_view(&mut ws, &project, 30).await;
    let secret = create_token(&mut ws, &project).await;
    let settings = connected_settings(&secret, &view.repos[0].repo);
    send_request(
        &mut ws,
        RequestId(32),
        Command::SetForge {
            project: project.clone(),
            settings,
        },
    )
    .await;
    expect_success(&mut ws, RequestId(32)).await;
    let link = seed_pr_link(&harness, &project).await;
    send_request(
        &mut ws,
        RequestId(33),
        Command::SyncForgeNow {
            project: project.clone(),
        },
    )
    .await;
    let event = wait_forge_changed(&mut ws, RequestId(33), &link.id().to_string()).await;
    let json = serde_json::to_string(&event).expect("json");
    assert!(!json.contains(TOKEN), "{json}");
    assert_eq!(event.id.as_str(), link.id().to_string());
    assert_eq!(event.project, project);
    let view = get_view(&mut ws, &project, 34).await;
    let listed = view
        .links
        .iter()
        .find(|item| item.id.as_str() == link.id().to_string())
        .expect("seeded link listed");
    assert_eq!(listed.number, 3);
    assert!(matches!(
        listed.ci,
        kas_protocol::ForgeCiDto::Failure { .. }
    ));
    assert!(matches!(
        event.kind,
        kas_protocol::ForgeLinkKindDto::PullRequest { .. }
    ));
}

#[tokio::test]
async fn forge_commands_on_unknown_project_are_not_found() {
    let (mut ws, _) = connect_welcomed("tok").await;
    let missing = ProjectId::new(Uuid::from_u128(99).to_string());
    let commands = [
        Command::GetForge {
            project: missing.clone(),
        },
        Command::SetForge {
            project: missing.clone(),
            settings: empty_settings(),
        },
        Command::VerifyForge {
            project: missing.clone(),
        },
        Command::DisconnectForge {
            project: missing.clone(),
        },
        Command::SyncForgeNow { project: missing },
    ];
    for (offset, command) in commands.into_iter().enumerate() {
        let id = RequestId(40 + u32::try_from(offset).expect("offset"));
        send_request(&mut ws, id, command).await;
        expect_not_found(&mut ws, id).await;
    }
}

#[tokio::test]
async fn forge_refuses_unconnected_verify_and_bad_settings() {
    let (mut ws, _harness, project, _git) = start_project().await;
    send_request(
        &mut ws,
        RequestId(50),
        Command::VerifyForge {
            project: project.clone(),
        },
    )
    .await;
    expect_bad_request(&mut ws, RequestId(50)).await;
    let mut bad = empty_settings();
    bad.import_label = Some("x".repeat(51));
    send_request(
        &mut ws,
        RequestId(51),
        Command::SetForge {
            project: project.clone(),
            settings: bad,
        },
    )
    .await;
    expect_bad_request(&mut ws, RequestId(51)).await;
    let mut http = empty_settings();
    http.connection = Some(ForgeConnectionDto {
        kind: ForgeKindDto::GitLab,
        api_base: "http://gitlab.example/api/v4".into(),
        token: kas_protocol::SecretId::new(Uuid::from_u128(5).to_string()),
        account: None,
    });
    send_request(
        &mut ws,
        RequestId(52),
        Command::SetForge {
            project,
            settings: http,
        },
    )
    .await;
    expect_bad_request(&mut ws, RequestId(52)).await;
}

fn empty_settings() -> ForgeSettingsDto {
    ForgeSettingsDto {
        connection: None,
        repos: Vec::new(),
        import_label: None,
        pr_on_approve: true,
        comments_to_fix_tasks: true,
        merge: ForgeMergeOptionsDto {
            require_ci_green: true,
            delete_branch_after_merge: true,
        },
    }
}

fn connected_settings(
    secret: &kas_protocol::SecretId,
    repo: &kas_protocol::RepoId,
) -> ForgeSettingsDto {
    ForgeSettingsDto {
        connection: Some(ForgeConnectionDto {
            kind: ForgeKindDto::GitHub,
            api_base: "https://api.github.com".into(),
            token: secret.clone(),
            account: None,
        }),
        repos: vec![ForgeRepoMapDto {
            repo: repo.clone(),
            slug: "acme/shop-api".into(),
        }],
        import_label: Some("kas".into()),
        merge: ForgeMergeOptionsDto {
            require_ci_green: false,
            delete_branch_after_merge: true,
        },
        ..empty_settings()
    }
}

fn assert_no_token(outcome: &Outcome) {
    let json = serde_json::to_string(outcome).expect("json");
    assert!(!json.contains(TOKEN), "{json}");
}

async fn start_project() -> (
    kas_server::testing::WsStream,
    kas_server::testing::UiHarness,
    ProjectId,
    tempfile::TempDir,
) {
    let (mut ws, harness) = connect_welcomed("tok").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let project = create_project(&mut ws, "Shop", path).await;
    (ws, harness, project, git)
}

async fn get_view(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
    id: u32,
) -> kas_protocol::ForgeViewDto {
    send_request(
        ws,
        RequestId(id),
        Command::GetForge {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Forge { view },
    } = expect_success(ws, RequestId(id)).await
    else {
        panic!("expected forge view");
    };
    view
}

async fn create_token(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
) -> kas_protocol::SecretId {
    send_request(
        ws,
        RequestId(21),
        Command::CreateSecret {
            project: project.clone(),
            name: "GITHUB_TOKEN".into(),
            description: "forge token".into(),
            scope: SecretScopeDto::Project,
            env: "default".into(),
            value: SensitiveString::new(TOKEN),
            roles: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Secret { secret },
    } = expect_success(ws, RequestId(21)).await
    else {
        panic!("expected secret");
    };
    secret.id
}

async fn seed_pr_link(harness: &UiHarness, project: &ProjectId) -> ForgeLink {
    let project = DomainProject::from_str(project.as_str()).expect("project");
    let loaded = harness
        .deps
        .projects
        .get(project)
        .await
        .expect("load")
        .expect("project");
    let task = kas_app::TaskService::new(harness.deps.clone())
        .create(
            project,
            TaskTitle::new("Catalog search").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task");
    let link = ForgeLink::new(NewForgeLink {
        id: ForgeLinkId::from_uuid(harness.deps.ids.next_uuid()),
        project,
        task: task.id(),
        repo: loaded.repos()[0].id(),
        kind: ForgeLinkKind::PullRequest {
            branch: "kas/w/search".into(),
            head_sha: "old-head".into(),
        },
        number: 3,
        url: "https://github.com/acme/shop-api/pull/3".into(),
        state: PrState::Open,
        ci: CiState::None,
        blocked: None,
        synced_at: OffsetDateTime::UNIX_EPOCH,
        cursor: None,
    })
    .expect("link");
    harness.forge_links.insert(&link).await.expect("insert");
    link
}

async fn wait_forge_changed(
    ws: &mut kas_server::testing::WsStream,
    id: RequestId,
    link_id: &str,
) -> kas_protocol::ForgeLinkDto {
    let mut done = false;
    let mut changed = None;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !(done && changed.is_some()) {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(frame) = recv_server_timeout(ws, remaining).await else {
            panic!("missing sync response or forge_changed");
        };
        match frame {
            ServerMessage::Response {
                id: got,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Done,
                    },
            } if got == id => done = true,
            ServerMessage::Response { id: got, outcome } if got == id => {
                panic!("sync failed: {outcome:?}")
            }
            ServerMessage::Event {
                event: Event::ForgeChanged { link, .. },
            } if link.id.as_str() == link_id => changed = Some(link),
            _ => {}
        }
    }
    changed.expect("event")
}

async fn expect_not_found(ws: &mut kas_server::testing::WsStream, id: RequestId) {
    assert_eq!(expect_failure(ws, id).await, ErrorCode::NotFound);
}

async fn expect_bad_request(ws: &mut kas_server::testing::WsStream, id: RequestId) {
    assert_eq!(expect_failure(ws, id).await, ErrorCode::BadRequest);
}

async fn expect_failure(ws: &mut kas_server::testing::WsStream, id: RequestId) -> ErrorCode {
    loop {
        match recv_server(ws).await {
            ServerMessage::Event { .. } => {}
            ServerMessage::Response {
                id: got,
                outcome: Outcome::Failure { error },
            } if got == id => return error.code,
            other => panic!("expected failure, got {other:?}"),
        }
    }
}
