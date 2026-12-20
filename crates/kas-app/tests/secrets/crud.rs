//! Create, list, delete and repo-suite checks.

use super::support::{LEAK, events_debug, fixture, new_secret, secret_value};
use kas_app::ports::SecretStore;
use kas_app::testing::suites::secret_repo;
use kas_app::testing::{FakeSecretRepo, InMemoryProjectRepo};
use kas_app::{AppError, ProjectScope};
use kas_domain::{SecretEnv, SecretScope};

#[tokio::test]
async fn secret_repo_suite_on_fake() {
    secret_repo::run(&InMemoryProjectRepo::new(), &FakeSecretRepo::new()).await;
}

#[tokio::test]
async fn create_list_duplicate_and_repo_filter() {
    let fx = fixture().await;
    let project_secret = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "SHARED"),
            secret_value(LEAK),
        )
        .await
        .expect("project secret");
    let repo_secret = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Repo { repo: fx.repo }, "default", "REPO_ONLY"),
            secret_value("fake-repo-value"),
        )
        .await
        .expect("repo secret");
    let other_repo = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Repo { repo: fx.repo }, "test", "TEST_ONLY"),
            secret_value("fake-test-value"),
        )
        .await
        .expect("test secret");

    let dup = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "SHARED"),
            secret_value("fake-other"),
        )
        .await;
    assert!(matches!(
        dup,
        Err(AppError::AlreadyExists {
            entity: "secret",
            ..
        })
    ));

    let listed = fx
        .service
        .list(fx.project, Some(fx.repo), Some(SecretEnv::default_env()))
        .await
        .expect("list");
    let names: Vec<_> = listed.iter().map(|item| item.name().as_str()).collect();
    assert!(names.contains(&"SHARED"));
    assert!(names.contains(&"REPO_ONLY"));
    assert!(!names.contains(&"TEST_ONLY"));
    assert_eq!(
        project_secret.key().as_str(),
        format!("secret.{}", project_secret.id())
    );
    assert!(fx.store.get(&repo_secret.key()).expect("get").is_some());
    assert!(fx.store.get(&other_repo.key()).expect("get").is_some());
    assert!(!events_debug(&fx.bus).contains(LEAK));
}

#[tokio::test]
async fn delete_and_project_purge_remove_vault_values() {
    let fx = fixture().await;
    let secret = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "TOKEN"),
            secret_value(LEAK),
        )
        .await
        .expect("create");
    fx.service
        .delete(ProjectScope::Owner, secret.id())
        .await
        .expect("delete");
    assert!(fx.store.get(&secret.key()).expect("vault").is_none());

    let again = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "TOKEN"),
            secret_value(LEAK),
        )
        .await
        .expect("recreate");
    fx.service
        .delete_project_secrets(fx.project)
        .await
        .expect("purge");
    assert!(fx.store.get(&again.key()).expect("vault").is_none());
    assert_eq!(
        fx.service.list(fx.project, None, None).await.expect("list"),
        [] as [kas_domain::Secret; 0]
    );
}
