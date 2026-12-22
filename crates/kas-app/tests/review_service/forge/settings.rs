//! Connect, verify, disconnect and repo mapping.

use super::support::{TOKEN, app_repo, forge_fx, settings_with};
use kas_app::AppError;
use kas_domain::{
    ForgeConnection, ForgeKind, ForgeOptions, ForgeRepoMap, ForgeSettings, ForgeSlug,
};
use url::Url;

fn conn(fx: &super::support::ForgeFx, secret: kas_domain::SecretId) -> ForgeConnection {
    let _ = fx;
    ForgeConnection::new(
        ForgeKind::GitHub,
        Url::parse("https://api.github.com").expect("url"),
        secret,
    )
    .expect("connection")
}

#[tokio::test]
async fn connect_verifies_and_stores_the_account() {
    let fx = forge_fx().await;
    let fresh = settings_with(&fx, Some("kas")).await;
    let stored = fx
        .svc
        .set_settings(fx.fx.project, fresh)
        .await
        .expect("connect");
    assert_eq!(
        stored.connection().and_then(|item| item.account()),
        Some("octo-user")
    );
    assert_eq!(
        fx.svc
            .settings(fx.fx.project)
            .await
            .expect("reload")
            .connection()
            .and_then(|item| item.account()),
        Some("octo-user")
    );
    assert!(
        fx.svc.is_polling(fx.fx.project),
        "connecting starts the poller"
    );
    fx.svc.shutdown();
}

#[tokio::test]
async fn refused_token_is_not_stored_and_never_echoed() {
    let fx = forge_fx().await;
    let fresh = settings_with(&fx, None).await;
    fx.forge.fail_next(AppError::Validation(format!(
        "token {TOKEN} lacks repo scope"
    )));
    let err = fx
        .svc
        .set_settings(fx.fx.project, fresh)
        .await
        .expect_err("refused");
    assert!(err.to_string().contains("lacks repo scope"));
    assert!(!err.to_string().contains(TOKEN));
    assert!(!fx.svc.is_polling(fx.fx.project));
}

#[tokio::test]
async fn unknown_repo_override_and_missing_secret_are_validation_errors() {
    let fx = forge_fx().await;
    let current = fx.svc.settings(fx.fx.project).await.expect("settings");
    let connection = current.connection().expect("connection").clone();
    let slug = ForgeSlug::new("acme/other").expect("slug");
    let stray = kas_domain::RepoId::from_uuid(uuid::Uuid::from_u128(99));
    let bad_repo = ForgeSettings::from_parts(
        Some(connection.clone()),
        vec![ForgeRepoMap::new(stray, slug)],
        None,
        ForgeOptions::default(),
    )
    .expect("settings");
    let err = fx
        .svc
        .set_settings(fx.fx.project, bad_repo)
        .await
        .expect_err("repo");
    assert!(matches!(err, AppError::Validation(_)));
    let ghost = kas_domain::SecretId::from_uuid(uuid::Uuid::from_u128(77));
    let bad_secret = ForgeSettings::from_parts(
        Some(conn(&fx, ghost)),
        Vec::new(),
        None,
        ForgeOptions::default(),
    )
    .expect("settings");
    let err = fx
        .svc
        .set_settings(fx.fx.project, bad_secret)
        .await
        .expect_err("secret");
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn repo_slugs_use_the_remote_and_overrides() {
    let fx = forge_fx().await;
    let slugs = fx.svc.repo_slugs(fx.fx.project).await.expect("slugs");
    assert_eq!(
        slugs,
        vec![(app_repo(), Some(ForgeSlug::new("acme/app").expect("slug")))]
    );
    let current = fx.svc.settings(fx.fx.project).await.expect("settings");
    let overridden = ForgeSettings::from_parts(
        current.connection().cloned(),
        vec![ForgeRepoMap::new(
            app_repo(),
            ForgeSlug::new("acme/renamed").expect("slug"),
        )],
        None,
        ForgeOptions::default(),
    )
    .expect("settings");
    let stored = fx
        .svc
        .set_settings(fx.fx.project, overridden)
        .await
        .expect("set");
    assert_eq!(stored.repos().len(), 1);
    let slugs = fx.svc.repo_slugs(fx.fx.project).await.expect("slugs");
    assert_eq!(
        slugs[0].1.as_ref().map(ForgeSlug::as_str),
        Some("acme/renamed")
    );
    fx.svc.shutdown();
}

#[tokio::test]
async fn sync_now_needs_a_connection() {
    let fx = forge_fx().await;
    fx.svc.disconnect(fx.fx.project).await.expect("disconnect");
    let err = fx
        .svc
        .sync_now(fx.fx.project)
        .await
        .expect_err("not connected");
    assert!(matches!(err, AppError::Validation(_)));
}
