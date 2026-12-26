//! Plan import: one changeset, undo, idempotence, reconcile, dry run.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fmt::Write as _;

use kas_app::ports::{CodeMapRepo, PlanRepo};
use kas_app::testing::{
    FakePlanRepo, InMemoryCodeMapRepo, MemoryFakes, ServiceBundle, service_bundle,
    write_bare_git_dir,
};
use kas_app::{PlanImportRequest, PlanImportService, PlanService};
use kas_domain::{
    BlobHash, ChangeAuthor, FileIndex, ItemStatus, Language, PlanNodeKind, ProjectId,
    Reconciliation, Symbol, SymbolKind, TaskStatus,
};
use std::sync::Arc;

const PLAN: &str = "\
# Example Product

## Phase 1 — Foundations

- [x] Storage layer `src/store.rs`
- [x] Missing piece `src/gone.rs`
- [ ] Search ranking pipeline `rank_symbols`

## Phase 2 — Later

- [ ] Docs
";

fn git_dir() -> tempfile::TempDir {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    git
}

struct Fx {
    bundle: ServiceBundle,
    plans: Arc<FakePlanRepo>,
    plan: Arc<PlanService>,
    importer: PlanImportService,
    project: ProjectId,
    _git: tempfile::TempDir,
    _other: tempfile::TempDir,
}

async fn fixture() -> Fx {
    let git = git_dir();
    let other = git_dir();
    let bundle = service_bundle("ImportA", "ImportB", git.path(), other.path()).await;
    let plans = Arc::new(FakePlanRepo::new());
    let plan = Arc::new(PlanService::new(
        bundle.deps.clone(),
        Arc::clone(&plans) as Arc<dyn PlanRepo>,
        MemoryFakes::new().records as Arc<dyn kas_app::ports::MemoryRepo>,
    ));
    bundle.changesets.bind_plan(Arc::clone(&plan));
    let code_map = Arc::new(InMemoryCodeMapRepo::new());
    let (repo, _) = bundle.first_repo();
    let blob = BlobHash::new("a".repeat(40)).expect("blob");
    let file = FileIndex {
        path: "src/store.rs".into(),
        repo: Some(repo),
        blob,
        language: Language::Rust,
        symbols: vec![Symbol {
            name: "rank_symbols".into(),
            qualified: "store::rank_symbols".into(),
            kind: SymbolKind::Function,
            path: "src/store.rs".into(),
            repo: Some(repo),
            line_start: 1,
            line_end: 2,
            signature: String::new(),
            doc: None,
            body: String::new(),
            rank: 0.0,
        }],
        references: Vec::new(),
    };
    code_map
        .save_file(bundle.project_id(), repo, &file)
        .await
        .expect("file");
    bundle.repo_files.set_content("docs/PLAN.md", PLAN);
    bundle
        .repo_files
        .set_subjects(vec!["feat: search ranking pipeline lands".into()]);
    let importer = PlanImportService::new(
        Arc::clone(&plan),
        code_map as Arc<dyn CodeMapRepo>,
        Arc::clone(&bundle.repo_files) as Arc<dyn kas_app::ports::RepoFiles>,
        Arc::clone(&bundle.changesets),
    );
    Fx {
        project: bundle.project_id(),
        bundle,
        plans,
        plan,
        importer,
        _git: git,
        _other: other,
    }
}

fn request(files: &[&str], dry_run: bool) -> PlanImportRequest {
    PlanImportRequest {
        files: files.iter().map(|f| (*f).to_owned()).collect(),
        dry_run,
        ..PlanImportRequest::default()
    }
}

fn author(fx: &Fx) -> ChangeAuthor {
    ChangeAuthor::Agent {
        agent: fx.bundle.agent,
    }
}

async fn tasks(fx: &Fx) -> Vec<kas_domain::Task> {
    fx.bundle
        .deps
        .tasks
        .list_by_project(fx.project)
        .await
        .expect("tasks")
}

#[tokio::test]
async fn dry_run_stores_nothing_and_previews() {
    let fx = fixture().await;
    let out = fx
        .importer
        .import(fx.project, author(&fx), request(&["docs/PLAN.md"], true))
        .await
        .expect("dry");
    assert!(out.changeset.is_none());
    assert!(
        out.preview.contains("Phase 1 Foundations: 3 items"),
        "{}",
        out.preview
    );
    assert!(out.preview.contains("Mismatches: 2"), "{}", out.preview);
    assert_eq!(tasks(&fx).await.len(), 0);
    assert_eq!(fx.plans.nodes(fx.project).await.expect("nodes").len(), 0);
}

#[tokio::test]
async fn import_is_one_changeset_with_undo_and_no_duplicates() {
    let fx = fixture().await;
    let out = fx
        .importer
        .import(fx.project, author(&fx), request(&["docs/PLAN.md"], false))
        .await
        .expect("import");
    let id = out.changeset.expect("changeset");
    let sheet = fx
        .bundle
        .changesets
        .get(fx.project, id)
        .await
        .expect("sheet");
    assert_eq!(sheet.items().len(), 1);
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Applied));

    let all = tasks(&fx).await;
    assert_eq!(all.len(), 4);
    assert!(all.iter().all(|t| t.import_source().is_some()));
    let done = all
        .iter()
        .filter(|t| matches!(t.status(), TaskStatus::Done))
        .count();
    assert_eq!(done, 2);
    let nodes = fx.plans.nodes(fx.project).await.expect("nodes");
    assert!(nodes.iter().any(|n| n.kind() == PlanNodeKind::Product));
    assert!(
        nodes
            .iter()
            .any(|n| n.title() == "Example Product" && n.source().is_some())
    );
    assert_eq!(fx.plans.phases(fx.project).await.expect("phases").len(), 2);
    let flagged = nodes.iter().filter(|n| n.needs_check()).count();
    assert!(flagged >= 1);

    // A task made by hand survives re-import and undo.
    let hand = {
        let title = kas_domain::TaskTitle::new("Hand made").expect("title");
        let role = kas_domain::RoleName::new("core").expect("role");
        kas_app::TaskService::new(fx.bundle.deps.clone())
            .create(fx.project, title, kas_domain::TaskSpec::default(), role)
            .await
            .expect("hand")
    };
    fx.importer
        .import(fx.project, author(&fx), request(&["docs/PLAN.md"], false))
        .await
        .expect("again");
    assert_eq!(tasks(&fx).await.len(), 5, "no duplicates");

    fx.bundle
        .changesets
        .undo(fx.project, id, None)
        .await
        .expect("undo");
    let left = tasks(&fx).await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id(), hand.id());
    assert_eq!(fx.plans.phases(fx.project).await.expect("phases").len(), 0);
}

async fn import_plan_md(fx: &Fx) {
    fx.importer
        .import(fx.project, author(fx), request(&["docs/PLAN.md"], false))
        .await
        .expect("import");
}

#[tokio::test]
async fn reconcile_reports_mismatches_only_and_accept_sticks() {
    let fx = fixture().await;
    import_plan_md(&fx).await;
    let found = fx
        .importer
        .reconcile(fx.project, None)
        .await
        .expect("reconcile");
    let titles: Vec<_> = found
        .iter()
        .map(|m| (m.title.as_str(), m.verdict))
        .collect();
    assert!(titles.contains(&("Missing piece", Reconciliation::MarkedDoneLooksMissing)));
    assert!(titles.contains(&(
        "Search ranking pipeline",
        Reconciliation::MarkedTodoLooksDone
    )));
    assert_eq!(found.len(), 2);
    let bad = fx.importer.reconcile(fx.project, Some("nonsense")).await;
    assert!(bad.is_err());
    let _ = &fx.plan;
}

#[tokio::test]
async fn refused_inputs() {
    let fx = fixture().await;
    for file in ["/etc/plan.md", "../plan.md", ".env", "docs/.env.local"] {
        let err = fx
            .importer
            .import(fx.project, author(&fx), request(&[file], true))
            .await
            .expect_err(file);
        assert!(matches!(err, kas_app::AppError::Validation(_)), "{file}");
    }
    let err = fx
        .importer
        .import(fx.project, author(&fx), request(&["src/main.rs"], true))
        .await
        .expect_err("not a plan file");
    assert!(err.to_string().contains("Nothing to import") || err.to_string().contains("give"));
}

#[tokio::test]
async fn big_plan_answer_stays_small() {
    let fx = fixture().await;
    let mut md = String::from("# Big\n");
    for phase in 1..=10 {
        writeln!(md, "## Phase {phase} — Part {phase}").expect("write");
        for item in 0..30 {
            writeln!(
                md,
                "- [x] Item {phase}-{item} `src/missing_{phase}_{item}.rs`"
            )
            .expect("write");
        }
    }
    fx.bundle.repo_files.set_content("docs/BIG.md", &md);
    let out = fx
        .importer
        .import(fx.project, author(&fx), request(&["docs/BIG.md"], true))
        .await
        .expect("dry");
    assert_eq!(out.mismatches.len(), 300);
    assert!(
        out.preview.lines().count() <= 170,
        "{}",
        out.preview.lines().count()
    );
    assert!(out.preview.len() <= 14_000, "{}", out.preview.len());
    assert!(out.preview.contains("… 250 more"));
}

#[tokio::test]
async fn reimport_never_changes_a_status_the_workflow_moved() {
    let fx = fixture().await;
    import_plan_md(&fx).await;
    let docs = tasks(&fx)
        .await
        .into_iter()
        .find(|t| t.title().as_str() == "Docs")
        .expect("docs");
    let scope = kas_app::ProjectScope::Project(fx.project);
    kas_app::TaskService::new(fx.bundle.deps.clone())
        .apply(scope, docs.id(), kas_domain::TaskCommand::Start)
        .await
        .expect("start");
    // The markdown now says Docs is done; the stored task stays where the workflow put it.
    fx.bundle
        .repo_files
        .set_content("docs/PLAN.md", PLAN.replace("- [ ] Docs", "- [x] Docs"));
    fx.importer
        .import(fx.project, author(&fx), request(&["docs/PLAN.md"], false))
        .await
        .expect("again");
    let after = tasks(&fx).await;
    let docs = after
        .iter()
        .find(|t| t.title().as_str() == "Docs")
        .expect("docs");
    assert!(matches!(docs.status(), TaskStatus::InProgress));
    assert_eq!(after.len(), 4);
}
