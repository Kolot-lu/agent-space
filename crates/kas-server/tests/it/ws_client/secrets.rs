//! `/ui` secret commands, `SecretsChanged`, and no seeded value in output JSON.

use super::*;
use kas_protocol::{
    Command, CommandOutput, EnvImportItemDto, Event, Outcome, RequestId, SecretScopeDto,
    SensitiveString,
};

const SEEDED: &str = "fake-ws-secret-value";

#[tokio::test]
async fn secret_commands_round_trip_without_leaking_values() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secrets-crud").await;
    let project = agent.project_id.clone();
    send_request(
        &mut ws,
        RequestId(90),
        Command::CreateSecret {
            project: project.clone(),
            name: "WS_TOKEN".into(),
            description: "ws token".into(),
            scope: SecretScopeDto::Project,
            env: "default".into(),
            value: SensitiveString::new(SEEDED),
            roles: None,
        },
    )
    .await;
    let created = expect_success(&mut ws, RequestId(90)).await;
    assert_no_seeded(&created);
    let Outcome::Success {
        output: CommandOutput::Secret { secret },
    } = created
    else {
        panic!("expected Secret");
    };
    assert_eq!(secret.name, "WS_TOKEN");
    let secret_id = secret.id.clone();
    await_secrets_changed(&mut ws).await;

    send_request(
        &mut ws,
        RequestId(91),
        Command::ListSecrets {
            project: project.clone(),
            repo: None,
            env: None,
        },
    )
    .await;
    let listed = expect_success(&mut ws, RequestId(91)).await;
    assert_no_seeded(&listed);
    let Outcome::Success {
        output: CommandOutput::Secrets { secrets },
    } = listed
    else {
        panic!("expected Secrets");
    };
    assert_eq!(secrets.len(), 1);

    send_request(
        &mut ws,
        RequestId(92),
        Command::UpdateSecret {
            secret: secret_id.clone(),
            description: Some("updated".into()),
            value: Some(SensitiveString::new("fake-ws-secret-next")),
        },
    )
    .await;
    let updated = expect_success(&mut ws, RequestId(92)).await;
    assert_no_seeded(&updated);
    assert!(
        !serde_json::to_string(&updated)
            .expect("json")
            .contains("fake-ws-secret-next")
    );

    send_request(
        &mut ws,
        RequestId(95),
        Command::DeleteSecret { secret: secret_id },
    )
    .await;
    let deleted = expect_success(&mut ws, RequestId(95)).await;
    assert_no_seeded(&deleted);
    assert!(matches!(
        deleted,
        Outcome::Success {
            output: CommandOutput::Done
        }
    ));
}

#[tokio::test]
async fn env_scan_and_import_round_trip_without_leaking_values() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("secret-env").await;
    let project = agent.project_id.clone();
    let (repo, repo_path) = project_repo(&harness, &project).await;
    harness
        .secret_files
        .put(&repo_path, ".env", &format!("FROM_ENV={SEEDED}\n"), false);
    send_request(
        &mut ws,
        RequestId(93),
        Command::ScanEnvFiles {
            project: project.clone(),
        },
    )
    .await;
    let scanned = expect_success(&mut ws, RequestId(93)).await;
    assert_no_seeded(&scanned);
    let Outcome::Success {
        output: CommandOutput::EnvFindings { findings },
    } = scanned
    else {
        panic!("expected EnvFindings");
    };
    assert!(findings.iter().any(|item| item.relative == ".env"));

    send_request(
        &mut ws,
        RequestId(94),
        Command::ImportEnv {
            project: project.clone(),
            repo,
            relative: ".env".into(),
            env: "default".into(),
            items: vec![EnvImportItemDto {
                name: "FROM_ENV".into(),
                description: "from env".into(),
            }],
            overwrite: false,
            delete_source: false,
        },
    )
    .await;
    let imported = expect_success(&mut ws, RequestId(94)).await;
    assert_no_seeded(&imported);
}

async fn project_repo(
    harness: &UiHarness,
    project: &kas_protocol::ProjectId,
) -> (kas_protocol::RepoId, std::path::PathBuf) {
    let id: kas_domain::ProjectId = project.as_str().parse().expect("project");
    let loaded = harness
        .deps
        .projects
        .get(id)
        .await
        .expect("get")
        .expect("project");
    let repo = &loaded.repos()[0];
    (
        kas_protocol::RepoId::new(repo.id().to_string()),
        repo.path().to_path_buf(),
    )
}

async fn await_secrets_changed(ws: &mut kas_server::testing::WsStream) {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(message) = recv_server_timeout(ws, remaining).await else {
            panic!("expected SecretsChanged");
        };
        if matches!(
            message,
            ServerMessage::Event {
                event: Event::SecretsChanged { .. }
            }
        ) {
            return;
        }
    }
}

fn assert_no_seeded(outcome: &Outcome) {
    let json = serde_json::to_string(outcome).expect("json");
    assert!(!json.contains(SEEDED), "{json}");
}
