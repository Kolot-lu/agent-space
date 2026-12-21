//! Compact pack fixture: one project, memory fakes and a context builder.

use kas_app::ports::{MemoryRepo, PlanRepo, SearchIndex, SummaryRepo};
use kas_app::services::{ContextService, MemoryService, TaskService};
use kas_app::testing::{
    FakePlanRepo, MemoryFakes, RecordingEventBus, rejecting_memory_deps, sample_worker,
    save_plan_node, save_plan_phase,
};
use kas_app::{Deps, ProjectScope};
use kas_domain::test_support::abs_path;
use kas_domain::{
    AgentId, Chunk, ChunkSource, MemoryKind, MemoryRecord, MemoryRecordId, Message, MessageId,
    MessageKind, ModuleSummary, NewRecord, Phase, PhaseId, PlanNode, PlanNodeId, Project,
    ProjectId, ProjectName, Recipient, RecordStatus, Repo, RepoId, RepoName, RoleName, SearchKind,
    Sender, Task, TaskId, TaskSpec, TaskTitle,
};
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

pub(crate) struct PackFx {
    pub(crate) deps: Deps,
    pub(crate) fakes: MemoryFakes,
    pub(crate) memory: Arc<MemoryService>,
    pub(crate) context: ContextService,
    pub(crate) tasks: TaskService,
    pub(crate) plans: Arc<FakePlanRepo>,
    pub(crate) project: ProjectId,
}

pub(crate) async fn pack_fx() -> PackFx {
    pack_fx_repo(true).await
}

pub(crate) async fn pack_fx_with_repo() -> PackFx {
    pack_fx_repo(true).await
}

async fn pack_fx_repo(with_repo: bool) -> PackFx {
    let deps = rejecting_memory_deps(Arc::new(RecordingEventBus::new()));
    let fakes = MemoryFakes::new();
    let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
    let context = ContextService::new(deps.clone(), Arc::clone(&memory));
    let tasks = TaskService::new(deps.clone());
    let plans = Arc::new(FakePlanRepo::new());
    let project = store_project(&deps, with_repo).await;
    PackFx {
        deps,
        fakes,
        memory,
        context,
        tasks,
        plans,
        project,
    }
}

async fn store_project(deps: &Deps, with_repo: bool) -> ProjectId {
    let id = ProjectId::from_uuid(deps.ids.next_uuid());
    let name = ProjectName::new("Packs").expect("name");
    let mut project = Project::new(id, name, OffsetDateTime::UNIX_EPOCH);
    let root = abs_path("context-pack-root");
    project.set_root(root.clone()).expect("root");
    if with_repo {
        attach_repo(&mut project, deps, id, root);
    }
    deps.projects.save(&project).await.expect("project");
    id
}

fn attach_repo(project: &mut Project, deps: &Deps, id: ProjectId, root: std::path::PathBuf) {
    let repo = Repo::new(
        RepoId::from_uuid(deps.ids.next_uuid()),
        id,
        RepoName::new("main").expect("repo"),
        root,
        "trunk".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    project.set_repos(vec![repo]).expect("repos");
}

pub(crate) async fn built_pack(fx: &PackFx, title: &str) -> kas_domain::ContextPack {
    let task = create_task(fx, title, spec_with_files(&[])).await;
    owner_pack(fx, task.id(), None).await
}

pub(crate) async fn owner_pack(
    fx: &PackFx,
    task: TaskId,
    budget: Option<u32>,
) -> kas_domain::ContextPack {
    fx.context
        .build(ProjectScope::Owner, task, budget)
        .await
        .expect("pack")
}

pub(crate) async fn create_task(fx: &PackFx, title: &str, spec: TaskSpec) -> Task {
    fx.tasks
        .create(
            fx.project,
            TaskTitle::new(title).expect("title"),
            spec,
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create")
}

pub(crate) fn spec_with_files(files: &[&str]) -> TaskSpec {
    TaskSpec {
        description: "assemble a pack".into(),
        steps: vec!["read the card".into()],
        files: files.iter().map(|path| (*path).to_owned()).collect(),
        acceptance: vec!["budget holds".into()],
    }
}

async fn pack_repo(fx: &PackFx) -> RepoId {
    fx.deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("saved")
        .primary_repo()
        .expect("repo")
        .id()
}

pub(crate) async fn save_summary(fx: &PackFx, path: &str, text: &str, hash: &str) {
    fx.fakes
        .summaries
        .save(&ModuleSummary {
            project: fx.project,
            repo: pack_repo(fx).await,
            path: path.into(),
            text: text.into(),
            source_hash: hash.into(),
            generated_at: OffsetDateTime::UNIX_EPOCH,
        })
        .await
        .expect("summary");
}

pub(crate) async fn remember_kind(
    fx: &PackFx,
    kind: MemoryKind,
    title: &str,
    body: &str,
) -> MemoryRecord {
    fx.memory
        .remember(
            fx.project,
            Sender::User,
            NewRecord {
                kind,
                title: title.into(),
                body: body.into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("remember")
}

pub(crate) async fn seed_learning(
    fx: &PackFx,
    title: &str,
    body: &str,
    age_days: i64,
) -> MemoryRecordId {
    let id = MemoryRecordId::from_uuid(fx.deps.ids.next_uuid());
    let created = OffsetDateTime::UNIX_EPOCH - Duration::days(age_days);
    let record = MemoryRecord::restore(
        id,
        fx.project,
        MemoryKind::Learning,
        title.into(),
        body.into(),
        Vec::new(),
        Vec::new(),
        RecordStatus::Active,
        Sender::User,
        created,
        None,
        None,
    )
    .expect("learning");
    fx.fakes.records.save(&record).await.expect("save learning");
    fx.fakes
        .search
        .upsert_chunks(
            fx.project,
            &[Chunk {
                key: format!("rec:{id}"),
                kind: SearchKind::Learning,
                source: ChunkSource::Record(id),
                path: None,
                repo: None,
                title: title.into(),
                text: body.into(),
            }],
        )
        .await
        .expect("index learning");
    id
}

pub(crate) async fn assign(fx: &PackFx, task: TaskId, agent: AgentId) -> Task {
    fx.tasks
        .assign(ProjectScope::Owner, task, Some(agent))
        .await
        .expect("assign")
}

pub(crate) async fn unread_note(fx: &PackFx, agent: AgentId, body: &str, at: OffsetDateTime) {
    let message = Message::new(
        MessageId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        Sender::User,
        Recipient::Agent { id: agent },
        MessageKind::Note,
        "note".into(),
        body.into(),
        None,
        at,
    )
    .expect("message");
    fx.deps.messages.save(&message).await.expect("save message");
}

pub(crate) async fn worker_id(fx: &PackFx) -> AgentId {
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    fx.deps
        .agents
        .save(&sample_worker(id, fx.project, "worker"))
        .await
        .expect("worker");
    id
}

pub(crate) fn attach_plans(fx: &mut PackFx) {
    fx.context = ContextService::new(fx.deps.clone(), Arc::clone(&fx.memory))
        .with_plans(Arc::clone(&fx.plans) as Arc<dyn PlanRepo>);
}

pub(crate) async fn extra_project(fx: &PackFx) -> ProjectId {
    store_project(&fx.deps, false).await
}

pub(crate) async fn save_node(
    fx: &PackFx,
    project: ProjectId,
    title: &str,
    description: &str,
) -> PlanNode {
    save_plan_node(
        fx.deps.ids.as_ref(),
        fx.plans.as_ref(),
        project,
        title,
        description,
    )
    .await
    .expect("node")
}

pub(crate) async fn save_phase(fx: &PackFx, project: ProjectId, name: &str, goal: &str) -> Phase {
    save_plan_phase(fx.deps.ids.as_ref(), fx.plans.as_ref(), project, name, goal)
        .await
        .expect("phase")
}

pub(crate) async fn link_plan(
    fx: &PackFx,
    mut task: Task,
    nodes: Vec<PlanNodeId>,
    phase: Option<PhaseId>,
) -> Task {
    task.set_nodes(nodes).expect("nodes");
    task.set_phase(phase);
    fx.deps.tasks.save(&task).await.expect("save task");
    task
}

pub(crate) fn task_text(pack: &kas_domain::ContextPack) -> String {
    pack.sections
        .iter()
        .find(|section| section.kind == kas_domain::PackSectionKind::Task)
        .expect("task")
        .items
        .iter()
        .map(|item| item.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}
