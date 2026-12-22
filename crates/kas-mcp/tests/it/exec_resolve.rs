//! `POST /agent/secrets/resolve` status codes, grant changeset and audit rows.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::fixture;
use super::common::http::{combined_router, post_json_at};
use kas_app::{NewSecret, ProjectScope};
use kas_domain::{
    RoleFilter, RoleName, SecretEnv, SecretName, SecretScope, SecretUse, SecretValue,
};
use serde_json::{Value, json};

const VALUE: &str = "fake-exec-resolve-value";

async fn plant(
    fx: &super::common::fixture::Fixture,
    roles: Option<RoleFilter>,
) -> kas_domain::Secret {
    fx.app
        .secrets()
        .expect("secrets")
        .create(
            fx.project_id,
            NewSecret {
                name: SecretName::new("EXEC_TOKEN").expect("name"),
                description: "exec".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles,
            },
            SecretValue::new(VALUE).expect("value"),
        )
        .await
        .expect("create")
}

async fn post_resolve(
    fx: &super::common::fixture::Fixture,
    token: Option<&str>,
    body: Value,
) -> (axum::http::StatusCode, Value) {
    post_json_at(
        combined_router(fx),
        token,
        &body.to_string(),
        "/agent/secrets/resolve",
        false,
    )
    .await
}

async fn audit_rows(fx: &super::common::fixture::Fixture) -> Vec<SecretUse> {
    fx.app
        .secrets()
        .expect("secrets")
        .list_uses(ProjectScope::Project(fx.project_id), 20)
        .await
        .expect("audit")
}

#[tokio::test]
async fn resolve_returns_values_and_writes_audit() {
    let fx = fixture("kas-mcp-exec-resolve").await;
    let secret = plant(&fx, None).await;
    let (status, body) = post_resolve(
        &fx,
        Some("tok-worker"),
        json!({ "names": ["EXEC_TOKEN"], "command": "printenv EXEC_TOKEN" }),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");
    assert_eq!(body["values"]["EXEC_TOKEN"], VALUE);
    let rows = audit_rows(&fx).await;
    assert_eq!(rows.len(), 1);
    assert!(rows.iter().all(|row| row.secret() == secret.id()));
}

#[tokio::test]
async fn resolve_unknown_name_is_404_and_bad_token_is_401() {
    let fx = fixture("kas-mcp-exec-resolve-miss").await;
    let (missing, body) =
        post_resolve(&fx, Some("tok-worker"), json!({ "names": ["NO_SUCH"] })).await;
    assert_eq!(missing, axum::http::StatusCode::NOT_FOUND, "{body}");
    assert!(body.get("error").is_some(), "{body}");
    let (denied, _) = post_resolve(&fx, Some("nope"), json!({ "names": ["NO_SUCH"] })).await;
    assert_eq!(denied, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn resolve_ungranted_opens_changeset() {
    let fx = fixture("kas-mcp-exec-resolve-grant").await;
    plant(
        &fx,
        Some(RoleFilter::Roles(vec![
            RoleName::new("lead").expect("lead"),
        ])),
    )
    .await;
    let (status, body) =
        post_resolve(&fx, Some("tok-worker"), json!({ "names": ["EXEC_TOKEN"] })).await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED, "{body}");
    let id = body["changeset"].as_str().expect("changeset");
    assert!(body["message"].as_str().unwrap().contains("changeset"));
    assert!(body.get("values").is_none());
    fx.app
        .changesets()
        .expect("changesets")
        .get(fx.project_id, id.parse().expect("id"))
        .await
        .expect("changeset exists");
    let rows = audit_rows(&fx).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].outcome(),
        kas_domain::SecretUseOutcome::WaitingForUser
    );
}
