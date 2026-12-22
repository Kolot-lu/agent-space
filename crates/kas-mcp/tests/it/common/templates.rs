//! Template service wiring for the MCP fixture.

use kas_app::ports::{PlaceholderScrubber, RepoCloner, TemplateRepo, ToolingRepo};
use kas_app::testing::{FakeRepoCloner, FakeScrubber, FakeTemplateRepo};
use kas_app::{
    AutonomyService, ChangesetService, Deps, RulesService, SecretsService, SettingsService,
    TemplateDeps, TemplateService,
};
use std::sync::Arc;

/// Services a template is applied through.
pub(crate) struct Targets {
    pub rules: Arc<RulesService>,
    pub settings: Arc<SettingsService>,
    pub autonomy: Arc<AutonomyService>,
    pub secrets: Arc<SecretsService>,
    pub changesets: Arc<ChangesetService>,
}

/// Template service over the fixture's fakes.
pub(crate) fn service(
    deps: Deps,
    tooling: Arc<dyn ToolingRepo>,
    targets: Targets,
) -> Arc<TemplateService> {
    TemplateService::new(TemplateDeps {
        deps,
        repo: Arc::new(FakeTemplateRepo::new()) as Arc<dyn TemplateRepo>,
        tooling,
        rules: targets.rules,
        settings: targets.settings,
        autonomy: targets.autonomy,
        secrets: targets.secrets,
        changesets: targets.changesets,
        cloner: Arc::new(FakeRepoCloner::new()) as Arc<dyn RepoCloner>,
        scrubber: Arc::new(FakeScrubber) as Arc<dyn PlaceholderScrubber>,
        redaction: None,
    })
}
