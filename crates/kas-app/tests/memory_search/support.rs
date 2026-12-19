//! Shared fakes and project builders for memory search tests.

use kas_app::Deps;
use kas_app::ports::{CodeMapRepo, EmbedMode, Embedder, SearchIndex};
use kas_app::services::MemoryService;
use kas_app::testing::{MemoryFakes, RecordingEventBus, rejecting_memory_deps};
use kas_domain::test_support::abs_path;
use kas_domain::{
    BlobHash, FileIndex, Language, MemoryKind, MemoryQuery, NewRecord, Project, ProjectId,
    ProjectName, RecordLink, Repo, RepoId, RepoName, Sender, Symbol, SymbolKind,
};
use std::sync::Arc;
use time::OffsetDateTime;

pub(crate) struct Fixture {
    pub(crate) deps: Deps,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) fakes: MemoryFakes,
    pub(crate) service: MemoryService,
    pub(crate) project: ProjectId,
}

pub(crate) async fn fixture() -> Fixture {
    fixture_named("Memory", false).await
}

pub(crate) async fn fixture_with_repo() -> Fixture {
    fixture_named("MemoryRepo", true).await
}

async fn fixture_named(name: &str, with_repo: bool) -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn kas_app::EventBus>);
    let fakes = MemoryFakes::new();
    let service = MemoryService::new(deps.clone(), fakes.deps());
    let project = save_project(&deps, name, with_repo).await;
    Fixture {
        deps,
        bus,
        fakes,
        service,
        project,
    }
}

pub(crate) async fn save_project(deps: &Deps, name: &str, with_repo: bool) -> ProjectId {
    let id = ProjectId::from_uuid(deps.ids.next_uuid());
    let mut project = Project::new(
        id,
        ProjectName::new(name).expect("project name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    let root = abs_path(format!("memory-search-{name}"));
    project.set_root(root.clone()).expect("root");
    if with_repo {
        let repo = Repo::new(
            RepoId::from_uuid(deps.ids.next_uuid()),
            id,
            RepoName::new("main").expect("repo name"),
            root,
            "main".into(),
            None,
            Vec::new(),
        )
        .expect("repo");
        project.set_repos(vec![repo]).expect("repos");
    }
    deps.projects.save(&project).await.expect("save project");
    id
}

pub(crate) fn fact(title: &str, body: &str, path: Option<&str>) -> NewRecord {
    NewRecord {
        kind: MemoryKind::Fact,
        title: title.into(),
        body: body.into(),
        tags: Vec::new(),
        links: path.map_or_else(Vec::new, |value| vec![RecordLink::Path(value.into())]),
    }
}

pub(crate) async fn remember_fact(fx: &Fixture, title: &str, body: &str, path: Option<&str>) {
    fx.service
        .remember(fx.project, Sender::User, fact(title, body, path))
        .await
        .expect("remember");
}

pub(crate) async fn embed_project_chunks(fx: &Fixture) {
    let model = fx.fakes.embedder.model();
    let pending = fx
        .fakes
        .search
        .unembedded(fx.project, &model, 100)
        .await
        .expect("unembedded");
    let texts: Vec<String> = pending.iter().map(|chunk| chunk.text.clone()).collect();
    let vectors = fx
        .fakes
        .embedder
        .embed(&texts, EmbedMode::Document)
        .await
        .expect("embed");
    let pairs: Vec<(String, Vec<f32>)> = pending
        .iter()
        .zip(vectors)
        .map(|(chunk, vector)| (chunk.key.clone(), vector))
        .collect();
    fx.fakes
        .search
        .store_vectors(fx.project, &model, &pairs)
        .await
        .expect("store vectors");
}

pub(crate) fn query(text: &str) -> MemoryQuery {
    MemoryQuery::new(text)
}

pub(crate) fn sample_file(path: &str, symbols: Vec<Symbol>) -> FileIndex {
    FileIndex {
        path: path.into(),
        blob: BlobHash::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").expect("blob"),
        language: Language::Rust,
        symbols,
        references: Vec::new(),
    }
}

pub(crate) fn sample_symbol(path: &str, name: &str, rank: f64, signature: &str) -> Symbol {
    Symbol {
        name: name.into(),
        qualified: name.into(),
        kind: SymbolKind::Function,
        path: path.into(),
        line_start: 1,
        line_end: 2,
        signature: signature.into(),
        doc: None,
        body: String::new(),
        rank,
    }
}

pub(crate) async fn save_symbols(fx: &Fixture, repo: RepoId, file: &FileIndex) {
    fx.fakes
        .code_map
        .save_file(fx.project, repo, file)
        .await
        .expect("save file");
}

pub(crate) fn dummy_repo() -> RepoId {
    RepoId::from_uuid(uuid::Uuid::from_u128(7))
}

pub(crate) fn memory_changed_count(fx: &Fixture) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                kas_app::AppEvent::MemoryChanged { project } if *project == fx.project
            )
        })
        .count()
}
