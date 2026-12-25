//! Fixture helpers for memory index and embedding-queue tests.

use kas_app::ProjectService;
use kas_app::ports::{Embedder, SearchIndex};
use kas_app::services::MemoryService;
use kas_app::testing::{
    MemoryFakes, RecordingEventBus, monogram_new_project, rejecting_memory_deps, write_bare_git_dir,
};
use kas_domain::{BlobHash, FileIndex, Language, ProjectId, Symbol, SymbolKind};
use std::sync::Arc;
use uuid::Uuid;

pub(crate) struct Fixture {
    pub(crate) _dir: tempfile::TempDir,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) fakes: MemoryFakes,
    pub(crate) service: MemoryService,
    pub(crate) project: ProjectId,
    pub(crate) repo: kas_domain::RepoId,
    pub(crate) deps: kas_app::Deps,
}

pub(crate) async fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn kas_app::EventBus>);
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "main");
    let created = ProjectService::new(deps.clone())
        .create(monogram_new_project("Demo", dir.path().to_path_buf()))
        .await
        .expect("create project");
    let fakes = MemoryFakes::new();
    let service = MemoryService::new(deps.clone(), fakes.deps());
    Fixture {
        _dir: dir,
        bus,
        fakes,
        service,
        project: created.id(),
        repo: created.primary_repo().expect("repo").id(),
        deps,
    }
}

pub(crate) fn blob(tag: u8) -> BlobHash {
    BlobHash::new(format!("{tag:02x}").repeat(20)).expect("blob hash")
}

fn rust_file(path: &str, hash: BlobHash, qualified: &str, token: &str) -> FileIndex {
    FileIndex {
        path: path.to_owned(),
        repo: None,
        blob: hash,
        language: Language::Rust,
        symbols: vec![symbol(path, qualified, token)],
        references: Vec::new(),
    }
}

fn symbol(path: &str, qualified: &str, token: &str) -> Symbol {
    Symbol {
        name: qualified.to_owned(),
        qualified: qualified.to_owned(),
        kind: SymbolKind::Function,
        path: path.to_owned(),
        repo: None,
        line_start: 1,
        line_end: 3,
        signature: format!("fn {qualified}()"),
        doc: Some(format!("docs for {qualified}")),
        body: format!("{{ {token} }}"),
        rank: 0.0,
    }
}

pub(crate) fn seed_file(fx: &Fixture, path: &str, hash: &BlobHash, qualified: &str, token: &str) {
    fx.fakes
        .indexer
        .insert(rust_file(path, hash.clone(), qualified, token));
    fx.fakes
        .files
        .set_content(path, format!("fn {qualified}() {{}}"));
}

pub(crate) fn seed_alpha_beta(fx: &Fixture) -> (BlobHash, BlobHash) {
    let hash_a = blob(1);
    let hash_b = blob(2);
    seed_file(fx, "src/alpha.rs", &hash_a, "alpha", "alphatoken");
    seed_file(fx, "src/beta.rs", &hash_b, "beta", "betatoken");
    fx.fakes.files.set_tracked(vec![
        ("src/alpha.rs".into(), hash_a.clone()),
        ("src/beta.rs".into(), hash_b.clone()),
    ]);
    (hash_a, hash_b)
}

pub(crate) fn unknown_project() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(u128::MAX))
}

pub(crate) async fn keyword_keys(fx: &Fixture, query: &str) -> Vec<String> {
    fx.fakes
        .search
        .keyword(fx.project, query, &[], 10)
        .await
        .expect("keyword")
}

pub(crate) async fn chunk_keys(fx: &Fixture, keys: &[String]) -> Vec<String> {
    fx.fakes
        .search
        .chunks(fx.project, keys)
        .await
        .expect("chunks")
        .into_iter()
        .map(|chunk| chunk.key)
        .collect()
}

pub(crate) async fn coverage(fx: &Fixture) -> (u64, u64) {
    let model = fx.fakes.embedder.model();
    fx.fakes
        .search
        .coverage(fx.project, &model)
        .await
        .expect("coverage")
}

pub(crate) fn symbol_key(repo: kas_domain::RepoId, path: &str, qualified: &str) -> String {
    format!("sym:{repo}:{path}:{qualified}")
}

/// Per-blob key form used before keys became stable across edits.
pub(crate) fn blob_symbol_key(
    repo: kas_domain::RepoId,
    hash: &BlobHash,
    qualified: &str,
) -> String {
    format!("sym:{repo}:{}:{qualified}", hash.as_str())
}

/// Scripts `path` to index into one symbol per `(qualified, token)` entry.
pub(crate) fn seed_symbols(fx: &Fixture, path: &str, hash: &BlobHash, entries: &[(&str, &str)]) {
    let mut file = rust_file(path, hash.clone(), entries[0].0, entries[0].1);
    file.symbols = entries
        .iter()
        .map(|(qualified, token)| symbol(path, qualified, token))
        .collect();
    fx.fakes.indexer.insert(file);
    fx.fakes
        .files
        .set_content(path, "fn placeholder() {}".to_owned());
}

pub(crate) fn memory_changed_count(fx: &Fixture) -> usize {
    fx.bus.memory_changed_count(fx.project)
}

/// Scripts `path` to index into two symbols that share `qualified` (the store refuses it).
pub(crate) fn seed_duplicate_file(fx: &Fixture, path: &str, hash: &BlobHash, qualified: &str) {
    let mut file = rust_file(path, hash.clone(), qualified, "duptoken");
    let mut repeat = symbol(path, qualified, "duptoken");
    repeat.line_start = 5;
    repeat.line_end = 7;
    file.symbols.push(repeat);
    fx.fakes.indexer.insert(file);
    fx.fakes
        .files
        .set_content(path, format!("fn {qualified}() {{}}"));
}
