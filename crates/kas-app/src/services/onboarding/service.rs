//! [`OnboardingService`]: scan repos, propose one System changeset, store findings.

use super::build::{Known, build_items};
use super::note::{NoteFacts, coordinator_note};
use super::rules_sync::KnownRules;
use crate::ports::{OnboardingRepo, RepoDetector, RepoFiles};
use crate::services::changeset::ChangesetService;
use crate::services::coordinator_note::note_coordinator;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult, Deps, MessageDeliverer};
use kas_domain::{ChangeAuthor, ChangesetId, ProjectId, RepoFindings, RepoId};
use std::sync::Arc;

/// Result of one onboarding run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Onboarding {
    /// Changeset that holds the onboarding items.
    pub id: ChangesetId,
    /// Findings stored for that changeset, one entry per scanned repo.
    pub findings: Vec<(RepoId, RepoFindings)>,
}

/// Scans a project's repos and builds the onboarding changeset.
pub struct OnboardingService {
    notes: Arc<dyn MessageDeliverer>,
    pub(super) files: Arc<dyn RepoFiles>,
    pub(super) onboarding: Arc<dyn OnboardingRepo>,
    detector: Arc<dyn RepoDetector>,
    pub(super) changesets: Arc<ChangesetService>,
    pub(super) deps: Deps,
}

impl OnboardingService {
    /// Builds the service over shared deps, changesets, detection, findings storage and repo files.
    #[must_use]
    pub fn new(
        deps: Deps,
        changesets: Arc<ChangesetService>,
        detector: Arc<dyn RepoDetector>,
        onboarding: Arc<dyn OnboardingRepo>,
        files: Arc<dyn RepoFiles>,
        notes: Arc<dyn MessageDeliverer>,
    ) -> Arc<Self> {
        Arc::new(Self {
            notes,
            files,
            onboarding,
            detector,
            changesets,
            deps,
        })
    }

    /// Detects every repo, proposes one System changeset and stores the findings.
    ///
    /// A re-run proposes only rules the project does not have yet, updates waiting imported
    /// proposals whose text changed, and leaves out secret keys that are already imported.
    ///
    /// # Errors
    /// Missing project, every repo failing detection, changeset validation, or storage failures.
    pub async fn onboard(
        &self,
        project: ProjectId,
        started_by: ChangeAuthor,
    ) -> AppResult<Onboarding> {
        let loaded = load_project(&self.deps, project).await?;
        let (mut findings, skipped) = self.detect_repos(loaded.repos()).await;
        if findings.is_empty() {
            return Err(AppError::Runtime(
                "onboarding detection failed for every repository".into(),
            ));
        }
        let targets = self.changesets.targets();
        let rules = KnownRules::load(&targets.rules, project).await?;
        let secrets = targets.secrets.list(project, None, None).await?;
        let known = Known {
            rules: &rules,
            secrets: &secrets,
        };
        let built = build_items(self.files.as_ref(), &loaded, &mut findings, &known).await;
        let updated = self.apply_rule_updates(project, built.updates).await;
        let reason = self.reason(&started_by).await;
        let sheet = self
            .changesets
            .propose(project, ChangeAuthor::System, reason, built.kinds)
            .await?;
        self.onboarding
            .save(sheet.id(), project, self.deps.clock.now(), &findings)
            .await?;
        let mut facts = NoteFacts::from_stored(&loaded, &sheet, &findings);
        facts.skipped = skipped;
        facts.rules_updated = updated;
        facts.rules_kept = built.kept_rules;
        facts.rules_capped = built.capped_rules;
        facts.dropped_keys = built.dropped_keys;
        note_coordinator(
            self.deps.agents.as_ref(),
            self.notes.as_ref(),
            project,
            coordinator_note(&facts),
            "onboarding",
        )
        .await;
        Ok(Onboarding {
            id: sheet.id(),
            findings,
        })
    }

    /// Loads stored findings for an onboarding changeset of `project`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the changeset or findings are missing or belong to another project.
    pub async fn findings(
        &self,
        project: ProjectId,
        id: ChangesetId,
    ) -> AppResult<Vec<(RepoId, RepoFindings)>> {
        self.changesets.get(project, id).await?;
        self.onboarding.get(id).await?.ok_or(AppError::NotFound {
            entity: "onboarding findings",
            id: id.to_string(),
        })
    }

    async fn detect_repos(
        &self,
        repos: &[kas_domain::Repo],
    ) -> (Vec<(RepoId, RepoFindings)>, Vec<String>) {
        let mut findings = Vec::new();
        let mut skipped = Vec::new();
        for repo in repos {
            let detector = Arc::clone(&self.detector);
            let path = repo.path().to_path_buf();
            let label = repo.name().as_str().to_owned();
            match tokio::task::spawn_blocking(move || detector.detect(&path)).await {
                Ok(Ok(found)) => findings.push((repo.id(), found)),
                Ok(Err(_)) | Err(_) => skipped.push(label),
            }
        }
        super::nested::drop_nested_repos(repos, &mut findings);
        (findings, skipped)
    }

    async fn apply_rule_updates(
        &self,
        project: ProjectId,
        updates: Vec<(kas_domain::MemoryRecordId, kas_domain::RuleInput)>,
    ) -> usize {
        let mut done = 0;
        for (id, input) in updates {
            match self
                .changesets
                .targets()
                .rules
                .update_proposal(project, id, input)
                .await
            {
                Ok(_) => done += 1,
                Err(err) => tracing::warn!(%project, %err, "onboarding rule update failed"),
            }
        }
        done
    }

    async fn reason(&self, started_by: &ChangeAuthor) -> String {
        let label = match started_by {
            ChangeAuthor::System => {
                return "onboarding started automatically after the project was created".into();
            }
            ChangeAuthor::User => "user".into(),
            ChangeAuthor::Client { name } => format!("client {name}"),
            ChangeAuthor::Agent { agent } => match self.deps.agents.get(*agent).await {
                Ok(Some(row)) => format!("agent {}", row.name().as_str()),
                _ => format!("agent {agent}"),
            },
        };
        format!("onboarding started by {label}")
    }
}
