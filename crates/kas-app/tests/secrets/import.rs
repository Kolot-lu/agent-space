//! `.env*` scan and import checks.

use super::support::{
    LEAK, events_debug, fixture, import_request, name, new_secret, secret_value, seed_env,
};
use kas_app::AppError;
use kas_app::ports::SecretStore;
use kas_domain::{SecretEnv, SecretScope};
use std::path::Path;

#[tokio::test]
async fn scan_lists_keys_without_values_and_marks_imported() {
    let fx = fixture().await;
    seed_env(
        &fx,
        ".env",
        "DATABASE_URL=fake-scan-value\nlower=fake-bad\nEMPTY=\n",
        false,
    );
    fx.service
        .create(
            fx.project,
            new_secret(
                SecretScope::Repo { repo: fx.repo },
                "default",
                "DATABASE_URL",
            ),
            secret_value("fake-already"),
        )
        .await
        .expect("seed");
    let findings = fx.service.scan_env(fx.project).await.expect("scan");
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert_eq!(finding.env.as_str(), "default");
    assert!(!finding.example);
    let debug = format!("{finding:?}");
    assert!(!debug.contains("fake-scan-value"));
    assert!(!debug.contains(LEAK));
    let db = finding
        .keys
        .iter()
        .find(|key| key.name == "DATABASE_URL")
        .expect("key");
    assert!(db.valid_name);
    assert!(db.imported);
    assert!(
        finding
            .keys
            .iter()
            .any(|key| key.name == "lower" && !key.valid_name)
    );
    assert!(finding.skipped_lines >= 1);
}

#[tokio::test]
async fn import_reads_values_from_the_file_only() {
    let fx = fixture().await;
    seed_env(
        &fx,
        ".env",
        "DATABASE_URL=fake-import-value\nAPI_TOKEN=fake-token-value\n",
        false,
    );
    let result = fx
        .service
        .import_env(
            fx.project,
            import_request(
                &fx,
                ".env",
                SecretEnv::default_env(),
                "DATABASE_URL",
                "db",
                false,
                false,
            ),
        )
        .await
        .expect("import");
    assert_eq!(result.imported, vec![name("DATABASE_URL")]);
    let listed = fx
        .service
        .list(fx.project, Some(fx.repo), None)
        .await
        .expect("list");
    let stored = listed
        .iter()
        .find(|item| item.name().as_str() == "DATABASE_URL")
        .expect("imported");
    let value = fx.store.get(&stored.key()).expect("vault").expect("value");
    assert_eq!(value.expose(), "fake-import-value");
    let project = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("loaded");
    let repo_name = project
        .repos()
        .iter()
        .find(|repo| repo.id() == fx.repo)
        .expect("repo")
        .name()
        .as_str();
    assert_eq!(stored.source(), Some(format!("{repo_name}/.env").as_str()));
    assert!(!events_debug(&fx.bus).contains("fake-import-value"));
}

#[tokio::test]
async fn import_skips_existing_unless_overwrite_and_refuses_examples() {
    let fx = fixture().await;
    seed_env(&fx, ".env", "DATABASE_URL=fake-first\n", false);
    seed_env(&fx, ".env.example", "DATABASE_URL=fake-example\n", false);
    let request = |overwrite: bool| {
        import_request(
            &fx,
            ".env",
            SecretEnv::default_env(),
            "DATABASE_URL",
            "db",
            overwrite,
            false,
        )
    };
    fx.service
        .import_env(fx.project, request(false))
        .await
        .expect("first");
    let skipped = fx
        .service
        .import_env(fx.project, request(false))
        .await
        .expect("skip");
    assert_eq!(skipped.skipped_existing, vec![name("DATABASE_URL")]);
    seed_env(&fx, ".env", "DATABASE_URL=fake-second\n", false);
    fx.service
        .import_env(fx.project, request(true))
        .await
        .expect("overwrite");
    let listed = fx.service.list(fx.project, None, None).await.expect("list");
    let stored = &listed[0];
    let value = fx.store.get(&stored.key()).expect("vault").expect("value");
    assert_eq!(value.expose(), "fake-second");

    let example = fx
        .service
        .import_env(
            fx.project,
            import_request(
                &fx,
                ".env.example",
                SecretEnv::default_env(),
                "DATABASE_URL",
                "db",
                false,
                false,
            ),
        )
        .await;
    assert!(matches!(example, Err(AppError::Validation(_))));
}

#[tokio::test]
async fn import_deletes_source_only_after_store_and_refuses_tracked() {
    let fx = fixture().await;
    seed_env(&fx, ".env", "DATABASE_URL=fake-delete-src\n", false);
    fx.service
        .import_env(
            fx.project,
            import_request(
                &fx,
                ".env",
                SecretEnv::default_env(),
                "DATABASE_URL",
                "db",
                false,
                true,
            ),
        )
        .await
        .expect("import+delete");
    assert!(!fx.files.contains(&fx.repo_path, Path::new(".env")));

    seed_env(&fx, ".env.local", "LOCAL_KEY=fake-tracked\n", true);
    let tracked = fx
        .service
        .import_env(
            fx.project,
            import_request(
                &fx,
                ".env.local",
                SecretEnv::new("local").expect("env"),
                "LOCAL_KEY",
                "local",
                false,
                true,
            ),
        )
        .await;
    assert!(matches!(tracked, Err(AppError::Validation(_))));
    assert!(fx.files.contains(&fx.repo_path, Path::new(".env.local")));
}
