//! `kas export` and `kas import --dry-run` against a temp data dir.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::ToolingRepo;
use kas_app::{ArchiveOptions, ProjectRepo, TaskRepo};
use kas_daemon::{ExportCliArgs, run_export_io, run_inspect_io};
use kas_domain::test_support::abs_path;
use kas_domain::{
    EnvBinding, EnvValue, McpServerConfig, McpServerId, McpServerInput, McpServerName,
    McpTransport, Project, ProjectId, ProjectName, Repo, RoleFilter, RoleName, Task, TaskId,
    TaskSpec, TaskTitle, ToolSource,
};
use kas_store::Store;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use uuid::Uuid;

const PROJECT: u128 = 9001;

/// Saves a project with the given id, name, root and repos.
pub(crate) async fn save_project(
    store: &Store,
    id: u128,
    name: &str,
    root: PathBuf,
    repos: Vec<Repo>,
) -> ProjectId {
    let project = ProjectId::from_uuid(Uuid::from_u128(id));
    let mut entity = Project::new(
        project,
        ProjectName::new(name).expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(root).expect("root");
    entity.set_repos(repos).expect("repos");
    store.projects().save(&entity).await.expect("project");
    project
}

/// Saves one task of the `core` role.
pub(crate) async fn save_task(store: &Store, project: ProjectId, id: u128, title: &str) {
    let task = Task::new(
        TaskId::from_uuid(Uuid::from_u128(id)),
        project,
        TaskTitle::new(title).expect("title"),
        TaskSpec::default(),
        RoleName::new("core").expect("role"),
    );
    store.tasks().save(&task).await.expect("task");
}

async fn seed(data: &Path) -> ProjectId {
    let store = Store::open(&data.join("kas.db")).expect("store");
    let project = save_project(&store, PROJECT, "Cli Demo", abs_path("cli-demo"), vec![]).await;
    save_task(&store, project, 9002, "Ship it").await;
    let plain = EnvValue::Plain {
        value: "fake-cli-check-value".into(),
    };
    let env = vec![EnvBinding::env("SERVICE_TOKEN", plain).expect("env")];
    let transport = McpTransport::Stdio {
        command: "svc".into(),
        args: vec![],
        env,
    };
    let name = McpServerName::new("svc").expect("name");
    let input = McpServerInput::new(name, transport, RoleFilter::All).expect("input");
    let server = McpServerConfig::new(
        McpServerId::from_uuid(Uuid::from_u128(9003)),
        project,
        input,
        true,
        ToolSource::User,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("server");
    store.tooling().save_server(&server).await.expect("server");
    project
}

fn args(data: &Path, out: &Path) -> ExportCliArgs {
    ExportCliArgs {
        data_dir: Some(data.to_path_buf()),
        projects: vec!["Cli Demo".into()],
        all: false,
        options: ArchiveOptions::default(),
        output: out.to_path_buf(),
    }
}

async fn temp_data() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("temp");
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).expect("data");
    seed(&data).await;
    (dir, data)
}

#[tokio::test(flavor = "multi_thread")]
async fn export_then_dry_run_reports_without_writing() {
    let (dir, data) = temp_data().await;
    let file = dir.path().join("demo.agentspace");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run_export_io(args(&data, &file), &mut out, &mut err)
        .await
        .expect("export");
    assert!(file.is_file(), "{}", String::from_utf8_lossy(&err));
    let bytes = std::fs::read(&file).expect("archive");
    assert!(
        !bytes
            .windows(b"fake-cli-check-value".len())
            .any(|w| w == b"fake-cli-check-value")
    );
    let before = std::fs::read(data.join("kas.db")).expect("db");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run_inspect_io(Some(data.clone()), file.clone(), &mut out, &mut err)
        .await
        .expect("inspect");
    let text = String::from_utf8(out).expect("utf8");
    assert!(text.contains("Cli Demo"), "{text}");
    assert!(text.contains("a project with this id exists"), "{text}");
    assert!(text.contains("secret needed: SERVICE_TOKEN"), "{text}");
    assert!(text.contains("Dry run: nothing was changed."), "{text}");
    assert_eq!(std::fs::read(data.join("kas.db")).expect("db"), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn export_refuses_existing_file_and_unknown_project() {
    let (dir, data) = temp_data().await;
    let file = dir.path().join("demo.agentspace");
    std::fs::write(&file, b"keep").expect("existing");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        run_export_io(args(&data, &file), &mut out, &mut err).await,
        Err(2)
    );
    assert_eq!(std::fs::read(&file).expect("kept"), b"keep");
    let other = dir.path().join("other.agentspace");
    let mut missing = args(&data, &other);
    missing.projects = vec!["Nope".into()];
    let mut err = Vec::new();
    assert_eq!(
        run_export_io(missing, &mut Vec::new(), &mut err).await,
        Err(2)
    );
    assert!(String::from_utf8_lossy(&err).contains("unknown project"));
    assert!(!other.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn inspect_refuses_a_file_that_is_not_an_archive() {
    let (dir, data) = temp_data().await;
    let file = dir.path().join("junk.agentspace");
    std::fs::write(&file, b"not a zip").expect("junk");
    let mut err = Vec::new();
    let code = run_inspect_io(Some(data), file, &mut Vec::new(), &mut err).await;
    assert_eq!(code, Err(2));
}
