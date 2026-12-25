//! Fixture wiring for onboarding service tests.

use kas_app::ports::{ChangesetRepo, FeedRepo, OnboardingRepo, RepoDetector, RepoFiles};
use kas_app::testing::{
    FakeChangesetRepo, FakeEnvFiles, FakeOnboardingRepo, FakeRepoDetector, FakeRepoFiles,
    FakeToolingRepo, InMemoryFeedRepo, RecordingDeliverer, RecordingEventBus, allowed_connector,
    autonomy_service, deps_with_connector, load_settings, memory_and_rules, save_named_agent,
    secrets_service, tooling_service, two_named_projects, write_bare_git_dir,
};
use kas_app::{
    ChangesetService, ChangesetTargets, Deps, MessageDeliverer, OnboardingService, RulesService,
    build_agent_graph,
};
use kas_domain::{
    AgentId, AgentKind, ChangeKind, ChangesetId, EnvFileFound, ItemStatus, ProjectId, Repo,
    RepoFindings, RepoId, RepoName, RuleFileFormat, RuleFileFound,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) const SECRET: &str = "onboarding-secret-value-must-not-leak";

pub(crate) struct Fx {
    pub deps: Deps,
    pub feed: Arc<InMemoryFeedRepo>,
    pub notes: Arc<RecordingDeliverer>,
    pub files: Arc<FakeRepoFiles>,
    pub detector: Arc<FakeRepoDetector>,
    pub env_files: Arc<FakeEnvFiles>,
    pub secrets: Arc<kas_app::SecretsService>,
    pub rules: Arc<RulesService>,
    pub changesets: Arc<ChangesetService>,
    pub service: Arc<OnboardingService>,
    pub project: ProjectId,
    pub other: ProjectId,
    pub path_a: PathBuf,
    pub path_b: PathBuf,
    pub agent: AgentId,
    pub _git_a: tempfile::TempDir,
    pub _git_b: tempfile::TempDir,
    pub _other: tempfile::TempDir,
}

pub(crate) async fn fixture() -> Fx {
    let git_a = git_dir();
    let git_b = git_dir();
    let other = git_dir();
    let bus = Arc::new(RecordingEventBus::new());
    let connector = allowed_connector();
    let deps = deps_with_connector(&bus, &connector);
    let (project, other_project) =
        two_named_projects(&deps, "OnboardA", "OnboardB", git_a.path(), other.path()).await;
    let path_a = project.repos().first().expect("repo").path().to_path_buf();
    attach_repo(&deps, project.id(), git_b.path()).await;
    let agent = save_named_agent(&deps, project.id(), "lead", AgentKind::Coordinator).await;
    let feed = Arc::new(InMemoryFeedRepo::new());
    let notes = Arc::new(RecordingDeliverer::new());
    let env_files = Arc::new(FakeEnvFiles::new());
    let settings = load_settings(&connector, &bus).await;
    let (memory, rules, fakes) = memory_and_rules(&deps);
    let files = Arc::clone(&fakes.files);
    let secrets = Arc::new(secrets_service(&deps, &env_files));
    let tooling = Arc::new(tooling_service(
        &deps,
        (*secrets).clone(),
        &files,
        &Arc::new(FakeToolingRepo::new()),
    ));
    let autonomy = autonomy_service(
        &deps,
        &feed,
        Arc::clone(&notes) as Arc<dyn MessageDeliverer>,
    );
    let (agents, _) = build_agent_graph(deps.clone());
    let changesets = ChangesetService::new(
        deps.clone(),
        Arc::new(FakeChangesetRepo::new()) as Arc<dyn ChangesetRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        ChangesetTargets {
            settings,
            rules: Arc::clone(&rules),
            memory,
            secrets: Arc::clone(&secrets),
            autonomy,
            agents,
            tooling,
        },
    );
    let detector = Arc::new(FakeRepoDetector::new());
    let findings = Arc::new(FakeOnboardingRepo::new());
    let service = OnboardingService::new(
        deps.clone(),
        Arc::clone(&changesets),
        Arc::clone(&detector) as Arc<dyn RepoDetector>,
        findings as Arc<dyn OnboardingRepo>,
        Arc::clone(&files) as Arc<dyn RepoFiles>,
        Arc::clone(&notes) as Arc<dyn MessageDeliverer>,
    );
    Fx {
        deps,
        feed,
        notes,
        files,
        detector,
        env_files,
        secrets,
        rules,
        changesets,
        service,
        project: project.id(),
        other: other_project.id(),
        path_a,
        path_b: git_b.path().to_path_buf(),
        agent,
        _git_a: git_a,
        _git_b: git_b,
        _other: other,
    }
}

pub(crate) fn empty_findings(root: &Path) -> RepoFindings {
    serde_json::from_value(serde_json::json!({
        "root": root,
        "git": null,
        "stack": [],
        "rule_files": [],
        "env_files": [],
        "mcp_configs": [],
        "skills": [],
        "plan_files": [],
        "commands": [],
        "truncated": false,
    }))
    .expect("findings")
}

pub(crate) fn rule_file(path: &str) -> RuleFileFound {
    RuleFileFound {
        path: path.into(),
        format: RuleFileFormat::detect(path),
    }
}

pub(crate) fn env_file(path: &str, env: &str, example: bool, keys: &[&str]) -> EnvFileFound {
    EnvFileFound {
        path: path.into(),
        env: env.into(),
        example,
        keys: keys.iter().map(|key| (*key).to_owned()).collect(),
        empty_keys: Vec::new(),
        skipped_lines: 0,
        offered: false,
        skip_reason: None,
    }
}

fn git_dir() -> tempfile::TempDir {
    let git = tempfile::Builder::new()
        .prefix("onboard-git-")
        .tempdir()
        .expect("git");
    write_bare_git_dir(git.path(), "main");
    git
}

async fn attach_repo(deps: &Deps, project: ProjectId, path: &std::path::Path) {
    let mut loaded = deps
        .projects
        .get(project)
        .await
        .expect("get")
        .expect("project");
    let extra = Repo::new(
        RepoId::from_uuid(deps.ids.next_uuid()),
        project,
        RepoName::new("libs").expect("name"),
        path.to_path_buf(),
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    let mut repos = loaded.repos().to_vec();
    repos.push(extra);
    loaded.set_repos(repos).expect("repos");
    deps.projects.save(&loaded).await.expect("save");
}

/// Detector findings: `first` for the main repo, empty findings for the second.
pub(crate) fn seed_findings(fx: &Fx, first: RepoFindings) {
    fx.detector.insert(fx.path_a.clone(), first);
    fx.detector
        .insert(fx.path_b.clone(), empty_findings(&fx.path_b));
}

/// Main-repo findings whose only rules file is `AGENTS.md`.
pub(crate) fn agents_findings(fx: &Fx) -> RepoFindings {
    let mut first = empty_findings(&fx.path_a);
    first.rule_files = vec![rule_file("AGENTS.md")];
    first
}

/// Titles `Keep unique onboarding rule 000` … for the numbers in `range`.
pub(crate) fn numbered_titles(range: std::ops::Range<usize>) -> Vec<String> {
    range
        .map(|n| format!("Keep unique onboarding rule {n:03}"))
        .collect()
}

/// Pending `ImportSecrets` items of changeset `id`: repo, file path, environment, key count.
pub(crate) async fn pending_imports(
    fx: &Fx,
    id: ChangesetId,
) -> Vec<(RepoId, String, String, usize)> {
    let sheet = fx.changesets.get(fx.project, id).await.expect("sheet");
    sheet
        .items()
        .iter()
        .filter(|item| matches!(item.status(), ItemStatus::Pending))
        .filter_map(|item| match item.kind() {
            ChangeKind::ImportSecrets {
                repo,
                relative,
                env,
                items,
                ..
            } => Some((
                *repo,
                relative.to_string_lossy().replace('\\', "/"),
                env.as_str().to_owned(),
                items.len(),
            )),
            _ => None,
        })
        .collect()
}
