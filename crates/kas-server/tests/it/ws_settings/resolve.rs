use super::*;

#[tokio::test]
async fn resolve_follows_role_project_global() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    let _ = request_settings(
        &mut ws,
        30,
        Command::SetGlobalModels {
            defaults: defaults(("claude", "opus"), ("claude", "sonnet")),
        },
    )
    .await;
    let from_global = request_model(
        &mut ws,
        31,
        Command::ResolveModel {
            project: project.clone(),
            role: "core".into(),
            kind: AgentKind::Worker,
        },
    )
    .await;
    assert_eq!(from_global.model, "sonnet");

    let _ = request_settings(
        &mut ws,
        32,
        Command::SetProjectModels {
            project: project.clone(),
            defaults: Some(defaults(("claude", "opus"), ("fake", "fake-model"))),
        },
    )
    .await;
    let from_project = request_model(
        &mut ws,
        33,
        Command::ResolveModel {
            project: project.clone(),
            role: "core".into(),
            kind: AgentKind::Worker,
        },
    )
    .await;
    assert_eq!(from_project.model, "fake-model");

    let _ = request_settings(
        &mut ws,
        34,
        Command::SetRoleModel {
            project: project.clone(),
            role: "core".into(),
            model: Some(choice("cursor", "composer", None)),
        },
    )
    .await;
    let from_role = request_model(
        &mut ws,
        35,
        Command::ResolveModel {
            project,
            role: "core".into(),
            kind: AgentKind::Worker,
        },
    )
    .await;
    assert_eq!(
        (from_role.provider.as_str(), from_role.model.as_str()),
        ("cursor", "composer")
    );
}
