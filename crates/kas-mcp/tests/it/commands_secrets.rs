//! Secret grants requested by `run_command`, plus the settings summary.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::{Fixture, fixture};
use super::common::http::{call_coord_tool, call_worker_tool};
use kas_app::NewSecret;
use kas_app::testing::FakeProcessScript;
use kas_domain::{RoleFilter, RoleName, SecretEnv, SecretName, SecretScope, SecretValue};

const VALUE: &str = "s3cr3t-value-for-tests";

fn echo_script(line: &str) -> FakeProcessScript {
    FakeProcessScript {
        lines: vec![line.to_owned()],
        exit_code: 0,
        delay: None,
        rss_bytes: Some(256),
        pid: Some(3),
    }
}

async fn plant_lead_only(fx: &Fixture) -> kas_domain::Secret {
    let secrets = fx.app.secrets().expect("secrets");
    secrets
        .create(
            fx.project_id,
            NewSecret {
                name: SecretName::new("API_TOKEN").expect("token name"),
                description: "mcp grant".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles: Some(RoleFilter::Roles(vec![
                    RoleName::new("lead").expect("lead"),
                ])),
            },
            SecretValue::new(VALUE).expect("value"),
        )
        .await
        .expect("create")
}

fn id_after_changeset(text: &str) -> String {
    text.split("changeset ")
        .nth(1)
        .and_then(|rest| rest.split([' ', ')', '\n']).next())
        .expect("changeset id")
        .to_owned()
}

async fn status_text(fx: &Fixture, id: &str) -> String {
    call_coord_tool(fx, "changeset_status", &format!(r#"{{"id":"{id}"}}"#)).await
}

fn spawned_token(fx: &Fixture) -> Option<String> {
    fx.command_runner
        .spawn_envs()
        .last()
        .and_then(|env| env.iter().find(|(key, _)| key == "API_TOKEN"))
        .map(|(_, value)| value.clone())
}

#[tokio::test]
async fn ungranted_secret_asks_the_user_then_retry_succeeds() {
    let fx = fixture("kas-mcp-commands-secrets").await;
    let secret = plant_lead_only(&fx).await;
    let denied = call_worker_tool(
        &fx,
        "run_command",
        r#"{"argv":["echo","hi"],"class":"other","wait":"detached","secrets":["API_TOKEN"]}"#,
    )
    .await;
    assert!(
        denied.contains("secret API_TOKEN is not granted to role core"),
        "{denied}"
    );
    assert!(denied.contains("Retry after it is applied."), "{denied}");
    assert!(!denied.contains(VALUE), "{denied}");
    assert!(fx.command_runner.spawn_envs().is_empty(), "must not spawn");
    let id = id_after_changeset(&denied);
    let status = status_text(&fx, &id).await;
    assert!(
        status.contains("Allow lead,core to use secret API_TOKEN"),
        "{status}"
    );
    assert!(
        status.contains("set_secret_roles sensitive pending"),
        "{status}"
    );
    fx.app
        .changesets()
        .expect("changesets")
        .approve(fx.project_id, id.parse().expect("id"), None)
        .await
        .expect("approve");
    let listed = fx
        .app
        .secrets()
        .expect("secrets")
        .list(fx.project_id, None, None)
        .await
        .expect("list");
    let stored = listed
        .into_iter()
        .find(|item| item.id() == secret.id())
        .expect("stored");
    assert!(
        stored
            .roles()
            .matches(&RoleName::new("core").expect("core role"))
    );
    fx.command_runner.push_script(echo_script(VALUE));
    let ran = call_worker_tool(
        &fx,
        "run_command",
        r#"{"argv":["echo","hi"],"class":"other","wait":"detached","secrets":["API_TOKEN"]}"#,
    )
    .await;
    assert!(ran.contains("id="), "{ran}");
    assert!(!ran.contains(VALUE), "{ran}");
    assert_eq!(spawned_token(&fx).as_deref(), Some(VALUE));
}

#[tokio::test]
async fn propose_set_secret_roles_shows_the_summary() {
    let fx = fixture("kas-mcp-settings-secret-roles").await;
    let secret = plant_lead_only(&fx).await;
    let args = format!(
        r#"{{"reason":"grant core","items":[{{"type":"set_secret_roles","secret":"{}","name":"API_TOKEN","from":{{"type":"roles","roles":["lead"]}},"roles":{{"type":"roles","roles":["lead","core"]}}}}]}}"#,
        secret.id()
    );
    let proposed = call_coord_tool(&fx, "propose_settings_change", &args).await;
    assert!(
        proposed.contains("waiting for approval (sensitive)"),
        "{proposed}"
    );
    let sheets = fx
        .app
        .changesets()
        .expect("changesets")
        .list(fx.project_id, true, 10)
        .await
        .expect("open");
    let id = sheets.first().expect("changeset").id().to_string();
    let status = status_text(&fx, &id).await;
    assert!(
        status.contains("Allow lead,core to use secret API_TOKEN"),
        "{status}"
    );
}
