//! Seeded secret values must never appear in the SQLite file bytes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::SecretStore;
use kas_app::testing::{
    FakeEnvFiles, InMemorySecretStore, RecordingEventBus, rejecting_memory_deps,
};
use kas_app::{EnvImport, EnvImportItem, NewSecret, ProjectRepo, SecretRepo, SecretsService};
use kas_domain::test_support::abs_path;
use kas_domain::{
    Project, ProjectId, ProjectName, Repo, RepoId, RepoName, SecretEnv, SecretName, SecretScope,
    SecretValue,
};
use kas_store::Store;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

const LEAK: &str = "fake-leak-check-value";

#[tokio::test]
async fn sqlite_bytes_omit_created_and_imported_values() {
    let dir = tempfile::tempdir().expect("temp");
    let db_path = dir.path().join("kas.db");
    let store = Store::open(&db_path).expect("store");
    let repo_root = dir.path().join("repo");
    std::fs::create_dir_all(&repo_root).expect("repo");
    let (project, repo) = seed_project(&store, &repo_root).await;

    let files = Arc::new(FakeEnvFiles::new());
    files.put(
        &repo_root,
        ".env",
        "IMPORTED=fake-leak-check-value\n",
        false,
    );
    let vault = Arc::new(InMemorySecretStore::new());
    let service = secrets_service(&store, Arc::clone(&files), Arc::clone(&vault));

    service
        .create(
            project,
            NewSecret {
                name: SecretName::new("CREATED").expect("name"),
                description: "created".into(),
                scope: SecretScope::Project,
                env: SecretEnv::default_env(),
                roles: None,
            },
            SecretValue::new(LEAK).expect("value"),
        )
        .await
        .expect("create");
    service
        .import_env(
            project,
            EnvImport {
                repo: repo.id(),
                relative: ".env".into(),
                env: SecretEnv::default_env(),
                items: vec![EnvImportItem {
                    name: SecretName::new("IMPORTED").expect("name"),
                    description: "imported".into(),
                }],
                overwrite: false,
                delete_source: false,
            },
        )
        .await
        .expect("import");

    assert_eq!(
        store
            .secrets()
            .list_by_project(project)
            .await
            .expect("list")
            .len(),
        2
    );
    drop(service);
    drop(store);
    assert_no_leak(&db_path);
}

#[tokio::test]
async fn duplicate_scope_name_env_is_already_exists() {
    let store = Store::open_in_memory().expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(51));
    let mut entity = Project::new(
        project,
        ProjectName::new("Dup").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(abs_path("secret-dup")).expect("root");
    store.projects().save(&entity).await.expect("project");
    let first = sample_secret(1, project, "TOKEN");
    let second = sample_secret(2, project, "TOKEN");
    store.secrets().save(&first).await.expect("first");
    let err = store.secrets().save(&second).await.expect_err("dup");
    assert!(matches!(
        err,
        kas_app::AppError::AlreadyExists {
            entity: "secret",
            ..
        }
    ));
}

async fn seed_project(store: &Store, repo_root: &Path) -> (ProjectId, Repo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(50));
    let mut entity = Project::new(
        project,
        ProjectName::new("Leak").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(repo_root.to_path_buf()).expect("root");
    let repo = Repo::new(
        RepoId::from_uuid(Uuid::from_u128(52)),
        project,
        RepoName::new("main").expect("repo"),
        repo_root.to_path_buf(),
        "main".into(),
        None,
        vec![],
    )
    .expect("repo");
    entity.set_repos(vec![repo.clone()]).expect("repos");
    store.projects().save(&entity).await.expect("save");
    (project, repo)
}

fn secrets_service(
    store: &Store,
    files: Arc<FakeEnvFiles>,
    vault: Arc<InMemorySecretStore>,
) -> SecretsService {
    let bus = Arc::new(RecordingEventBus::new());
    let mut deps = rejecting_memory_deps(bus as Arc<dyn kas_app::EventBus>);
    deps.projects = Arc::new(store.projects());
    SecretsService::new(
        deps,
        Arc::new(store.secrets()),
        files as Arc<dyn kas_app::ports::EnvFiles>,
        vault as Arc<dyn SecretStore>,
    )
}

fn sample_secret(n: u128, project: ProjectId, name: &str) -> kas_domain::Secret {
    kas_domain::Secret::new(
        kas_domain::SecretId::from_uuid(Uuid::from_u128(n)),
        project,
        SecretName::new(name).expect("name"),
        String::new(),
        SecretScope::Project,
        SecretEnv::default_env(),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("secret")
}

fn assert_no_leak(db_path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let path = PathBuf::from(format!("{}{suffix}", db_path.display()));
        if !path.is_file() {
            continue;
        }
        let bytes = std::fs::read(&path).expect("read db");
        assert!(
            !contains_bytes(&bytes, LEAK.as_bytes()),
            "seeded value leaked into {}",
            path.display()
        );
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}
