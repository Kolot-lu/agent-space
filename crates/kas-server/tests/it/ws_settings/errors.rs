use super::*;

#[tokio::test]
async fn unknown_project_settings_commands_return_not_found() {
    let mut ws = open().await;
    let missing = kas_protocol::ProjectId::new("00000000-0000-7000-8000-000000000001");
    for (id, command) in [
        (
            60,
            Command::GetModelSettings {
                project: Some(missing.clone()),
            },
        ),
        (
            61,
            Command::SetProjectModels {
                project: missing.clone(),
                defaults: Some(defaults(("claude", "opus"), ("claude", "sonnet"))),
            },
        ),
        (
            62,
            Command::SetRoleModel {
                project: missing.clone(),
                role: "core".into(),
                model: Some(choice("claude", "opus", None)),
            },
        ),
        (
            63,
            Command::ResolveModel {
                project: missing,
                role: "core".into(),
                kind: AgentKind::Worker,
            },
        ),
    ] {
        send_request(&mut ws, RequestId(id), command).await;
        match expect_success(&mut ws, RequestId(id)).await {
            Outcome::Failure { error } => {
                assert_eq!(error.code, ErrorCode::NotFound, "command {id}");
                assert!(
                    error.message.contains("project"),
                    "command {id}: {}",
                    error.message
                );
            }
            Outcome::Success { output } => {
                panic!("expected NotFound for command {id}, got {output:?}")
            }
        }
    }
}

#[tokio::test]
async fn validation_error_maps_to_error_frame() {
    let mut ws = open().await;
    send_request(
        &mut ws,
        RequestId(40),
        Command::SetGlobalModels {
            defaults: ModelDefaults {
                coordinator: choice("no-mcp", "plain", None),
                worker: choice("claude", "sonnet", None),
            },
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(40)).await {
        Outcome::Failure { error } => {
            assert_eq!(error.code, ErrorCode::BadRequest);
            assert!(error.message.contains("MCP"));
        }
        Outcome::Success { output } => panic!("expected failure, got {output:?}"),
    }
}

#[tokio::test]
async fn spawn_agent_records_last_used() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    send_request(
        &mut ws,
        RequestId(50),
        Command::SpawnAgent {
            project: project.clone(),
            agent: NewAgent {
                name: "worker".into(),
                role: "core".into(),
                kind: AgentKind::Worker,
                model: choice("claude", "haiku", None),
                permission_mode: PermissionMode::Manual,
                task: None,
            },
        },
    )
    .await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(50)).await,
        Outcome::Success {
            output: CommandOutput::Agent { .. }
        }
    ));
    let settings = request_settings(
        &mut ws,
        51,
        Command::GetModelSettings {
            project: Some(project),
        },
    )
    .await;
    let last = settings.last_used.expect("last used");
    assert_eq!(
        (last.provider.as_str(), last.model.as_str()),
        ("claude", "haiku")
    );
}

#[tokio::test]
async fn spawn_agent_starts_a_short_model_id_as_the_catalogue_id() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    for (id, asked, expected) in [(60, "Composer", "composer"), (61, "composer", "composer")] {
        let request = RequestId(id);
        send_request(
            &mut ws,
            request,
            Command::SpawnAgent {
                project: project.clone(),
                agent: NewAgent {
                    name: format!("worker-{id}"),
                    role: "core".into(),
                    kind: AgentKind::Worker,
                    model: choice("cursor", asked, None),
                    permission_mode: PermissionMode::Manual,
                    task: None,
                },
            },
        )
        .await;
        let Outcome::Success {
            output: CommandOutput::Agent { agent },
        } = expect_success(&mut ws, request).await
        else {
            panic!("spawn {asked}");
        };
        assert_eq!(agent.model.model, expected);
    }
}

#[tokio::test]
async fn spawn_agent_refuses_an_unknown_model_with_a_clear_message() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    send_request(
        &mut ws,
        RequestId(70),
        Command::SpawnAgent {
            project,
            agent: NewAgent {
                name: "worker".into(),
                role: "core".into(),
                kind: AgentKind::Worker,
                model: choice("cursor", "no-such-model", None),
                permission_mode: PermissionMode::Manual,
                task: None,
            },
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(70)).await {
        Outcome::Failure { error } => {
            assert_eq!(error.code, ErrorCode::BadRequest);
            assert!(
                error.message.contains("unknown model `no-such-model`"),
                "{}",
                error.message
            );
        }
        Outcome::Success { output } => panic!("expected failure, got {output:?}"),
    }
}
