//! Fixture wiring for template service tests.

use crate::bundle_fx::{deref_to_bundle, git_dir};
use kas_app::ports::{PlaceholderScrubber, RepoCloner, TemplateRepo, ToolingRepo};
use kas_app::testing::{
    FakeRepoCloner, FakeScrubber, FakeTemplateRepo, ServiceBundle, service_bundle,
};
use kas_app::{
    ProjectScope, TemplateDeps, TemplateDoc, TemplateService, TemplateSource, project_skills_root,
};
use kas_domain::{
    AutonomyMode, AutonomyPolicy, ModelChoice, ModelId, ProjectId, ProviderId, RoleFilter,
    RoleName, RuleInput, RuleScope, SkillInput, SkillName, SkillSource,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) const LEAK: &str = "super-secret-template-token-value";

pub(crate) struct Fx {
    bundle: ServiceBundle,
    pub templates: Arc<TemplateService>,
    pub cloner: Arc<FakeRepoCloner>,
    pub project: ProjectId,
    pub other: ProjectId,
    pub dir: tempfile::TempDir,
    _git: tempfile::TempDir,
    _other_git: tempfile::TempDir,
    /// Staging folders live in the shared temp folder and carry only the process id, so tests
    /// that look at that folder must not overlap with tests that create them.
    _serial: tokio::sync::OwnedMutexGuard<()>,
}

deref_to_bundle!(Fx);

pub(crate) async fn fixture() -> Fx {
    static TEMP_FOLDER: std::sync::OnceLock<Arc<tokio::sync::Mutex<()>>> =
        std::sync::OnceLock::new();
    let serial = Arc::clone(TEMP_FOLDER.get_or_init(Arc::default))
        .lock_owned()
        .await;
    let git = git_dir();
    let other_git = git_dir();
    let bundle = service_bundle("TplA", "TplB", git.path(), other_git.path()).await;
    let store = Arc::new(FakeTemplateRepo::new());
    let cloner = Arc::new(FakeRepoCloner::new());
    let templates = TemplateService::new(TemplateDeps {
        deps: bundle.deps.clone(),
        repo: store as Arc<dyn TemplateRepo>,
        tooling: Arc::clone(&bundle.tooling_repo) as Arc<dyn ToolingRepo>,
        rules: Arc::clone(&bundle.rules),
        settings: Arc::clone(&bundle.settings),
        autonomy: Arc::clone(&bundle.autonomy),
        secrets: Arc::new(bundle.secrets.clone()),
        changesets: Arc::clone(&bundle.changesets),
        cloner: Arc::clone(&cloner) as Arc<dyn RepoCloner>,
        scrubber: Arc::new(FakeScrubber) as Arc<dyn PlaceholderScrubber>,
        redaction: None,
    });
    Fx {
        project: bundle.project_id(),
        other: bundle.other_id(),
        bundle,
        templates,
        cloner,
        dir: tempfile::tempdir().expect("dir"),
        _git: git,
        _other_git: other_git,
        _serial: serial,
    }
}

pub(crate) fn role(value: &str) -> RoleName {
    RoleName::new(value).expect("role")
}

pub(crate) fn claude_opus() -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new("claude").expect("provider"),
        model: ModelId::new("opus").expect("model"),
        reasoning_effort: None,
    }
}

pub(crate) fn rule(title: &str) -> RuleInput {
    RuleInput {
        title: title.to_owned(),
        body: format!("Why: {title}"),
        scope: RuleScope::Project,
        tags: vec!["seed".to_owned()],
        reason: None,
    }
}

pub(crate) fn semi_policy() -> AutonomyPolicy {
    AutonomyPolicy::new(AutonomyMode::Semi, 4, kas_domain::Budget::default()).expect("policy")
}

impl Fx {
    /// A project with a role model, two rules, a secret-backed MCP server, a skill and a
    /// non-default autonomy policy.
    pub(crate) async fn seed(&self, project: ProjectId) {
        self.settings
            .set_role_override(project, role("backend"), Some(claude_opus()))
            .await
            .expect("role");
        for title in [
            "Run the crate tests before finishing",
            "SQL only in the store",
        ] {
            self.rules
                .add_by_user(project, rule(title))
                .await
                .expect("rule");
        }
        let json = format!(
            r#"{{"mcpServers":{{"github":{{"command":"npx","args":["-y","gh"],"env":{{"TOKEN":"{LEAK}","DEBUG":"1"}}}}}}}}"#
        );
        self.tooling
            .add_from_json(ProjectScope::Owner, project, &json)
            .await
            .expect("server");
        self.add_skill(project, "rust-style").await;
        self.autonomy
            .set_policy(project, semi_policy())
            .await
            .expect("autonomy");
    }

    pub(crate) async fn add_skill(&self, project: ProjectId, name: &str) {
        let root = self.project_root(project);
        let src = self.dir.path().join(format!("src-{name}"));
        write_skill(&src, name);
        let skill = SkillName::new(name).expect("name");
        let input = SkillInput::new(
            skill,
            SkillSource::Folder {
                path: src.display().to_string(),
            },
            RoleFilter::All,
        )
        .expect("input");
        self.tooling
            .add_skill(ProjectScope::Owner, project, input, false)
            .await
            .expect("skill");
        write_skill(&project_skills_root(&root).join(name), name);
    }

    fn project_root(&self, project: ProjectId) -> PathBuf {
        if project == self.project {
            self.bundle.project.root().to_path_buf()
        } else {
            self.bundle.other.root().to_path_buf()
        }
    }

    pub(crate) async fn export_seeded(&self) -> PathBuf {
        self.seed(self.project).await;
        let path = self.dir.path().join("seeded.kastemplate");
        self.templates
            .export(self.project, "Seeded", "From the first project", &path)
            .await
            .expect("export")
    }

    pub(crate) async fn import_file(&self, path: &Path) -> String {
        self.templates
            .import(TemplateSource::File {
                path: path.to_path_buf(),
            })
            .await
            .expect("import")
            .id
    }

    pub(crate) fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, text).expect("write");
        path
    }
}

pub(crate) fn doc_of(bytes: &[u8]) -> TemplateDoc {
    TemplateDoc::parse(bytes).expect("doc")
}

fn write_skill(dir: &Path, name: &str) {
    std::fs::create_dir_all(dir).expect("skill dir");
    let text = format!("---\nname: {name}\ndescription: Keep Rust tidy\n---\n\n# {name}\n");
    std::fs::write(dir.join("SKILL.md"), text).expect("SKILL.md");
}
