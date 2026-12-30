//! Restarting a running command after a secret rotate.

use super::support::{await_status, fixture, long_script, secrets_with};
use kas_app::{
    NewSecret, ProjectScope, RunCommandRequest, SecretOutcome, SecretRequest, SecretsService,
};
use kas_domain::{
    CommandClass, CommandStatus, RoleFilter, SecretEnv, SecretName, SecretScope, SecretValue,
    WaitMode,
};

const OLD: &str = "s3cr3t-old-command-value";
const NEW: &str = "s3cr3t-new-command-value";

#[allow(clippy::panic)]
async fn resolve_ready(
    secrets: &SecretsService,
    project: kas_domain::ProjectId,
    command: Option<&str>,
) -> kas_app::ResolvedSecrets {
    match secrets
        .resolve(SecretRequest {
            project,
            agent: None,
            names: vec![SecretName::new("API_TOKEN").expect("name")],
            env: None,
            repo: None,
            cwd: None,
            command: command.map(str::to_owned),
        })
        .await
        .expect("resolve")
    {
        SecretOutcome::Ready(ready) => ready,
        SecretOutcome::NotGranted { .. } => panic!("granted"),
    }
}

#[tokio::test]
async fn rotate_lists_running_commands_and_restart_reinjects() {
    let fx = fixture().await;
    let (secrets, _, _) = secrets_with(&fx);
    let secret = secrets
        .create(
            fx.project_id,
            NewSecret {
                name: SecretName::new("API_TOKEN").expect("name"),
                description: "rotate".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles: Some(RoleFilter::All),
            },
            SecretValue::new(OLD).expect("value"),
        )
        .await
        .expect("create");
    let ready = resolve_ready(&secrets, fx.project_id, Some("sleep")).await;
    fx.runner.push_script(long_script(3));
    let run = fx
        .service
        .run(RunCommandRequest {
            project: fx.project_id,
            agent: None,
            argv: vec!["sleep".into(), "30".into()],
            cwd: None,
            class: Some(CommandClass::Other),
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: ready,
            task: None,
            description: None,
        })
        .await
        .expect("run");
    await_status(&fx.service, run.id(), |status| {
        matches!(status, CommandStatus::Running { .. })
    })
    .await;
    secrets
        .rotate(
            ProjectScope::Project(fx.project_id),
            secret.id(),
            SecretValue::new(NEW).expect("value"),
        )
        .await
        .expect("rotate");
    let affected = fx.service.runs_using_secret(fx.project_id, secret.name());
    assert_eq!(affected.len(), 1);
    assert_eq!(affected[0].id(), run.id());

    let restarted_secrets = resolve_ready(&secrets, fx.project_id, None).await;
    fx.runner.push_script(long_script(4));
    let restarted = fx
        .service
        .restart_with_secrets(
            ProjectScope::Project(fx.project_id),
            run.id(),
            restarted_secrets,
        )
        .await
        .expect("restart");
    assert_ne!(restarted.id(), run.id());
    await_status(&fx.service, restarted.id(), |status| {
        matches!(status, CommandStatus::Running { .. })
    })
    .await;
    let child = fx.runner.spawn_envs().last().cloned().expect("spawn");
    let value = child
        .iter()
        .find(|(name, _)| name == "API_TOKEN")
        .map(|(_, value)| value.as_str());
    assert_eq!(value, Some(NEW), "{child:?}");
    let _ = fx
        .service
        .kill(
            ProjectScope::Owner,
            restarted.id(),
            kas_domain::Killer::User,
            "test done".into(),
        )
        .await;
}
