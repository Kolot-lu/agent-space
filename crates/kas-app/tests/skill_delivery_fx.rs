//! Fixture helpers for launch skill delivery tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::ports::{EnvGuardFiles, RepoFiles, SkillFiles, ToolingRepo};
use kas_app::services::{ContextService, MemoryService};
use kas_app::testing::{
    FakeConnector, FakeEnvFiles, FakeEnvGuardFiles, FakeMcpAccess, FakeRepoFiles, FakeSkillFiles,
    FakeToolingRepo, FakeWorkspace, MemoryFakes, RecordingDeliverer, RecordingEventBus,
    mark_bare_git_committed, memory_deps_with_mcp, monogram_new_project, sample_model,
    secrets_service, write_bare_git_dir, write_skill_folder,
};
use kas_app::{
    AgentService, MailboxService, ProjectScope, ProjectService, TaskService, ToolingService,
};
use kas_domain::{
    AgentKind, AgentName, IsolationMode, PermissionMode, Project, RoleFilter, RoleName, SkillInput,
    SkillName, SkillSource,
};
use std::sync::Arc;

pub(crate) struct Fx {
    pub(crate) deps: kas_app::Deps,
    pub(crate) agents: Arc<AgentService>,
    pub(crate) tasks: TaskService,
    pub(crate) tooling: Arc<ToolingService>,
    pub(crate) context: ContextService,
    pub(crate) skill_files: Arc<FakeSkillFiles>,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) guard: Arc<FakeEnvGuardFiles>,
    pub(crate) project: Project,
    _git: tempfile::TempDir,
    _data: tempfile::TempDir,
}

pub(crate) async fn worktree_fx(skills_dir: bool) -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    mark_bare_git_committed(git.path(), "main");
    let fx = base_fx(git, skills_dir).await;
    ProjectService::new(fx.deps.clone())
        .set_isolation(fx.project.id(), IsolationMode::Worktrees)
        .await
        .expect("isolation");
    fx
}

pub(crate) async fn inplace_fx(skills_dir: bool) -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    base_fx(git, skills_dir).await
}

async fn base_fx(git: tempfile::TempDir, skills_dir: bool) -> Fx {
    let events: Arc<dyn kas_app::EventBus> = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(sample_model().provider, true);
    if skills_dir {
        connector.with_skills_dir(sample_model().provider, Some(".claude/skills".into()));
    }
    let tree: Arc<dyn kas_app::Workspace> = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join(format!("kas-skill-delivery-{}", uuid_leaf())),
    ));
    let mcp: Arc<dyn kas_app::McpAccess> = Arc::new(FakeMcpAccess::new());
    let mut deps = memory_deps_with_mcp(
        events,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        tree,
        mcp,
    );
    let guard = Arc::new(FakeEnvGuardFiles::new());
    deps.env_guard = Arc::clone(&guard) as Arc<dyn EnvGuardFiles>;
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::new(RecordingDeliverer::new()) as Arc<dyn kas_app::MessageDeliverer>,
    ));
    let agents = Arc::new(AgentService::new(deps.clone(), mailbox));
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("Demo", git.path().to_path_buf()))
        .await
        .expect("project");
    let data = tempfile::tempdir().expect("data");
    let skill_files = Arc::new(FakeSkillFiles::new());
    let env = Arc::new(FakeEnvFiles::new());
    let secrets = secrets_service(&deps, &env);
    let tooling = Arc::new(ToolingService::new(
        deps.clone(),
        Arc::new(FakeToolingRepo::new()) as Arc<dyn ToolingRepo>,
        Arc::new(FakeRepoFiles::new()) as Arc<dyn RepoFiles>,
        Arc::new(secrets),
        Arc::clone(&skill_files) as Arc<dyn SkillFiles>,
        data.path().to_path_buf(),
    ));
    agents.bind_tooling(Arc::clone(&tooling));
    let tasks = TaskService::new(deps.clone());
    tasks.bind_agents(Arc::clone(&agents));
    let fakes = MemoryFakes::new();
    let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
    let context = ContextService::new(deps.clone(), memory);
    context.bind_tooling(Arc::clone(&tooling));
    Fx {
        deps,
        agents,
        tasks,
        tooling,
        context,
        skill_files,
        connector,
        guard,
        project,
        _git: git,
        _data: data,
    }
}

pub(crate) async fn spawn_worker(fx: &Fx) -> kas_domain::Agent {
    fx.agents
        .spawn(
            fx.project.id(),
            AgentName::new("core").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Auto,
        )
        .await
        .expect("spawn")
}

pub(crate) async fn add_skill(fx: &Fx, name: &str, description: &str, roles: RoleFilter) {
    let folder = write_skill_folder(fx.project.root(), name, description);
    fx.tooling
        .add_skill(
            ProjectScope::Owner,
            fx.project.id(),
            SkillInput::new(
                SkillName::new(name).unwrap(),
                SkillSource::Folder {
                    path: folder.to_string_lossy().into_owned(),
                },
                roles,
            )
            .unwrap(),
            false,
        )
        .await
        .expect("add");
}

pub(crate) fn role_only(role: &str) -> RoleFilter {
    RoleFilter::Roles(vec![RoleName::new(role).unwrap()])
}

fn uuid_leaf() -> String {
    format!("{:?}", std::time::SystemTime::now())
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}
