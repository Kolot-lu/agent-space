//! In-memory [`TemplateService`] for UI harnesses.

use kas_app::ports::{PlaceholderScrubber, RepoCloner, TemplateRepo, ToolingRepo};
use kas_app::testing::{FakeRepoCloner, FakeScrubber, FakeTemplateRepo};
use kas_app::{
    AutonomyService, ChangesetService, Deps, RulesService, SecretsService, SettingsService,
    TemplateDeps, TemplateService,
};
use std::sync::Arc;

/// Everything a template service needs from the harness graph.
pub struct TestTemplateDeps {
    /// Shared application deps.
    pub deps: Deps,
    /// Stored MCP servers and skills.
    pub tooling: Arc<dyn ToolingRepo>,
    /// Rules.
    pub rules: Arc<RulesService>,
    /// Role model overrides.
    pub settings: Arc<SettingsService>,
    /// Autonomy policy.
    pub autonomy: Arc<AutonomyService>,
    /// Secrets.
    pub secrets: Arc<SecretsService>,
    /// Changesets.
    pub changesets: Arc<ChangesetService>,
}

/// Builds a template service over in-memory fakes and returns the recording cloner behind it.
#[must_use]
pub fn test_template_service(
    parts: TestTemplateDeps,
) -> (Arc<TemplateService>, Arc<FakeRepoCloner>) {
    let cloner = Arc::new(FakeRepoCloner::new());
    let service = TemplateService::new(TemplateDeps {
        deps: parts.deps,
        repo: Arc::new(FakeTemplateRepo::new()) as Arc<dyn TemplateRepo>,
        tooling: parts.tooling,
        rules: parts.rules,
        settings: parts.settings,
        autonomy: parts.autonomy,
        secrets: parts.secrets,
        changesets: parts.changesets,
        cloner: Arc::clone(&cloner) as Arc<dyn RepoCloner>,
        scrubber: Arc::new(FakeScrubber) as Arc<dyn PlaceholderScrubber>,
        redaction: None,
    });
    (service, cloner)
}
