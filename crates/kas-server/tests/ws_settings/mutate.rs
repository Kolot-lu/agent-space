use super::*;

#[tokio::test]
async fn set_get_round_trip_global_project_and_role() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    let global = request_settings(
        &mut ws,
        20,
        Command::SetGlobalModels {
            defaults: defaults(("claude", "opus"), ("claude", "sonnet")),
        },
    )
    .await;
    assert!(global.project.is_none());
    assert_eq!(global.roles.len(), 0);
    assert_eq!(global.global.coordinator.model, "opus");

    let with_project = request_settings(
        &mut ws,
        21,
        Command::SetProjectModels {
            project: project.clone(),
            defaults: Some(defaults(("claude", "haiku"), ("fake", "fake-model"))),
        },
    )
    .await;
    assert_eq!(
        with_project
            .project
            .as_ref()
            .map(|d| d.coordinator.model.as_str()),
        Some("haiku")
    );

    let with_role = request_settings(
        &mut ws,
        22,
        Command::SetRoleModel {
            project: project.clone(),
            role: "frontend".into(),
            model: Some(choice("cursor", "composer", Some("high"))),
        },
    )
    .await;
    assert_eq!(with_role.roles.len(), 1);
    assert_eq!(with_role.roles[0].role, "frontend");
    assert_eq!(
        with_role.roles[0].model.reasoning_effort.as_deref(),
        Some("high")
    );

    let got = request_settings(
        &mut ws,
        23,
        Command::GetModelSettings {
            project: Some(project),
        },
    )
    .await;
    assert!(got.project.is_some());
    assert_eq!(got.roles.len(), 1);
}

#[tokio::test]
async fn clear_project_and_role_with_none() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    let _ = request_settings(
        &mut ws,
        20,
        Command::SetProjectModels {
            project: project.clone(),
            defaults: Some(defaults(("claude", "haiku"), ("fake", "fake-model"))),
        },
    )
    .await;
    let _ = request_settings(
        &mut ws,
        21,
        Command::SetRoleModel {
            project: project.clone(),
            role: "frontend".into(),
            model: Some(choice("cursor", "composer", None)),
        },
    )
    .await;
    let cleared_role = request_settings(
        &mut ws,
        22,
        Command::SetRoleModel {
            project: project.clone(),
            role: "frontend".into(),
            model: None,
        },
    )
    .await;
    assert_eq!(cleared_role.roles.len(), 0);
    let cleared_project = request_settings(
        &mut ws,
        23,
        Command::SetProjectModels {
            project,
            defaults: None,
        },
    )
    .await;
    assert!(cleared_project.project.is_none());
}
