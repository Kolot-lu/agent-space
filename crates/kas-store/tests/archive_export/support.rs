//! Seed data and helpers shared by the archive tests.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{SecretStore, ToolingRepo};
use kas_app::testing::InMemorySecretStore;
use kas_app::{
    AgentRepo, ArchiveManifest, ArchiveOptions, ArchiveOrigin, ArchivePlan, ArchiveProject,
    ArchiveSink, MessageRepo, ProjectRepo, SecretRedaction, SecretRepo, TaskRepo,
};
use kas_domain::test_support::abs_path;
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, EnvBinding, EnvValue, McpServerConfig, McpServerId,
    McpServerInput, McpServerName, McpTransport, Message, MessageId, MessageKind, ModelChoice,
    ModelId, PermissionMode, Project, ProjectId, ProjectName, ProviderId, Recipient, Repo, RepoId,
    RepoName, RoleFilter, RoleName, Secret, SecretEnv, SecretId, SecretKey, SecretName,
    SecretScope, SecretValue, Sender, ToolSource,
};
use kas_store::Store;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

pub(crate) const LEAK: &str = "fake-leak-check-value";
pub(crate) const PROJECT: u128 = 700;

pub(crate) struct Seeded {
    pub(crate) dir: tempfile::TempDir,
    pub(crate) store: Store,
    pub(crate) redaction: Arc<SecretRedaction>,
}

pub(crate) async fn seed() -> Seeded {
    let dir = tempfile::tempdir().expect("temp");
    let store = Store::open(&dir.path().join("kas.db")).expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(PROJECT));
    let mut entity = Project::new(
        project,
        ProjectName::new("Archive Demo").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(abs_path("archive-demo")).expect("root");
    let repo = Repo::new(
        RepoId::from_uuid(Uuid::from_u128(701)),
        project,
        RepoName::new("core").expect("repo"),
        abs_path("archive-demo/core"),
        "main".into(),
        Some("https://example.com/demo/core.git".into()),
        vec![],
    )
    .expect("repo");
    entity.set_repos(vec![repo]).expect("repos");
    store.projects().save(&entity).await.expect("project");
    store
        .tasks()
        .save(&crate::common::sample_task(710, project, "First task"))
        .await
        .expect("task");
    let agent = AgentId::from_uuid(Uuid::from_u128(720));
    store
        .agents()
        .save(&sample_agent(agent, project))
        .await
        .expect("agent");
    store
        .messages()
        .save(&sample_message(project, agent))
        .await
        .expect("message");
    let secret_id = SecretId::from_uuid(Uuid::from_u128(730));
    let secret = Secret::new(
        secret_id,
        project,
        SecretName::new("API_TOKEN").expect("name"),
        String::new(),
        SecretScope::Project,
        SecretEnv::default_env(),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("secret");
    store.secrets().save(&secret).await.expect("secret");
    let vault = Arc::new(InMemorySecretStore::new());
    vault
        .set(
            &SecretKey::for_secret(secret_id),
            SecretValue::new(LEAK).expect("value"),
        )
        .expect("vault");
    store
        .tooling()
        .save_server(&sample_server(project, secret_id))
        .await
        .expect("server");
    seed_never_exported(&dir.path().join("kas.db"), project);
    let redaction = SecretRedaction::new(
        Arc::new(store.secrets()) as Arc<dyn SecretRepo>,
        vault as Arc<dyn SecretStore>,
        Arc::new(store.agents()) as Arc<dyn AgentRepo>,
    );
    Seeded {
        dir,
        store,
        redaction,
    }
}

pub(crate) fn sample_agent(id: AgentId, project: ProjectId) -> Agent {
    let provider = ProviderId::new("claude").expect("provider");
    let model = ModelChoice {
        provider,
        model: ModelId::new("opus").expect("model"),
        reasoning_effort: None,
    };
    let name = AgentName::new("worker-1").expect("name");
    let role = RoleName::new("core").expect("role");
    Agent::new(
        id,
        project,
        name,
        role,
        AgentKind::Worker,
        model,
        PermissionMode::Manual,
    )
}

pub(crate) fn sample_message(project: ProjectId, agent: AgentId) -> Message {
    let id = MessageId::from_uuid(Uuid::from_u128(740));
    let to = Recipient::Agent { id: agent };
    let (subject, body) = ("subject".to_owned(), "body".to_owned());
    Message::new(
        id,
        project,
        Sender::User,
        to,
        MessageKind::Note,
        subject,
        body,
        None,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("message")
}

pub(crate) fn sample_server(project: ProjectId, secret: SecretId) -> McpServerConfig {
    let env = vec![
        EnvBinding::env("API_TOKEN", EnvValue::Secret { id: secret }).expect("env"),
        EnvBinding::env(
            "DATABASE_URL",
            EnvValue::Plain {
                value: format!("postgres://user:{LEAK}@localhost/db"),
            },
        )
        .expect("env"),
        EnvBinding::env(
            "LOG_LEVEL",
            EnvValue::Plain {
                value: "debug".into(),
            },
        )
        .expect("env"),
    ];
    let name = McpServerName::new("github").expect("name");
    let transport = McpTransport::Stdio {
        command: "npx".into(),
        args: vec![format!("--key={LEAK}")],
        env,
    };
    let input = McpServerInput::new(name, transport, RoleFilter::All).expect("input");
    McpServerConfig::new(
        McpServerId::from_uuid(Uuid::from_u128(750)),
        project,
        input,
        true,
        ToolSource::User,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("server")
}

pub(crate) const NEVER: &str = "NEVER-EXPORTED-MARKER";

/// Rows in tables the archive must never read, each carrying [`NEVER`].
pub(crate) fn seed_never_exported(db_path: &Path, project: ProjectId) {
    let conn = rusqlite::Connection::open(db_path).expect("db");
    let project = project.to_string();
    conn.execute(
        "INSERT INTO forge_links (id, project_id, task_id, repo_id, kind, detail, number, url,
                                  state, ci, blocked, synced_at, cursor)
         VALUES ('f1', ?1, 't', 'r', 'pr', '', 1, ?2, 'open', 'none', NULL, 0, NULL)",
        rusqlite::params![project, format!("https://{NEVER}/pr/1")],
    )
    .expect("forge link");
    conn.execute(
        "INSERT INTO merge_entries (id, project_id, task_id, repo_id, repo_name, branch, target,
                                    step, attempts, queued_at, updated_at)
         VALUES ('m1', ?1, 't', 'r', 'core', ?2, 'main', 'queued', 0, 0, 0)",
        rusqlite::params![project, NEVER],
    )
    .expect("merge entry");
    conn.execute(
        "INSERT INTO storage_marks (project_id, rel_path, auto_since, approval_requested_by)
         VALUES (?1, ?2, NULL, NULL)",
        rusqlite::params![project, NEVER],
    )
    .expect("mark");
    conn.execute(
        "INSERT INTO paired_clients (client_key, name, permission, created_at)
         VALUES (?1, ?1, 'full', 0)",
        rusqlite::params![NEVER],
    )
    .expect("paired client");
    conn.execute(
        "INSERT INTO remote_audit (client_key, client_name, command, at, outcome)
         VALUES ('k', 'n', ?1, 0, 'ok')",
        rusqlite::params![NEVER],
    )
    .expect("audit");
    conn.execute(
        "INSERT INTO command_output_bytes (run_id, project_id, agent_id, at, raw_bytes,
                                           delivered_bytes)
         VALUES (?1, ?2, NULL, 0, 1, 1)",
        rusqlite::params![NEVER, project],
    )
    .expect("run");
}

pub(crate) fn plan(seeded: &Seeded, path: &Path, options: ArchiveOptions) -> ArchivePlan {
    ArchivePlan {
        path: path.to_path_buf(),
        projects: vec![ArchiveProject {
            id: ProjectId::from_uuid(Uuid::from_u128(PROJECT)),
            name: "Archive Demo".into(),
            redactor: None,
            skills_root: None,
        }],
        options,
        app_version: "0.0.0".into(),
        exported_at: "2026-01-01T00:00:00Z".into(),
        source: ArchiveOrigin {
            device_name: "test".into(),
            os: "linux".into(),
        },
    }
    .with_redaction(seeded)
}

pub(crate) trait WithRedaction {
    fn with_redaction(self, seeded: &Seeded) -> Self;
}

impl WithRedaction for ArchivePlan {
    fn with_redaction(mut self, seeded: &Seeded) -> Self {
        let project = ProjectId::from_uuid(Uuid::from_u128(PROJECT));
        let redactor = futures_block(seeded.redaction.ensure(project));
        self.projects[0].redactor = Some(redactor);
        self
    }
}

pub(crate) fn futures_block<T>(
    future: impl std::future::Future<Output = kas_app::AppResult<T>>,
) -> T {
    tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current()
            .block_on(future)
            .expect("future")
    })
}

pub(crate) fn unzip(archive: &Path, dest: &Path) {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).expect("open")).expect("zip");
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).expect("entry");
        let target = dest.join(entry.name().expect("name").as_ref() as &str);
        std::fs::create_dir_all(target.parent().expect("parent")).expect("dirs");
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("read");
        std::fs::write(target, bytes).expect("write");
    }
}

pub(crate) async fn export(
    seeded: &Seeded,
    options: ArchiveOptions,
) -> (ArchiveManifest, std::path::PathBuf) {
    let path = seeded.dir.path().join("out.agentspace");
    let _ = std::fs::remove_file(&path);
    let manifest = seeded
        .store
        .archive_writer()
        .write(&plan(seeded, &path, options), &|_| {})
        .await
        .expect("write");
    (manifest, path)
}

pub(crate) fn all() -> ArchiveOptions {
    ArchiveOptions {
        include_history: true,
        include_index: true,
        include_attachments: true,
    }
}
