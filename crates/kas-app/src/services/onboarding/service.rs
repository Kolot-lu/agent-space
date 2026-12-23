//! [`OnboardingService`]: scan repos, propose one System changeset, store findings.

use super::build::build_items;
use crate::ports::{OnboardingRepo, RepoDetector, RepoFiles};
use crate::services::changeset::ChangesetService;
use crate::services::coordinator_note::note_coordinator;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult, Deps, MessageDeliverer};
use kas_domain::{ChangeAuthor, ChangesetId, ProjectId, RepoFindings, RepoId};
use std::fmt::Write;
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
    onboarding: Arc<dyn OnboardingRepo>,
    detector: Arc<dyn RepoDetector>,
    changesets: Arc<ChangesetService>,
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
    /// # Errors
    /// Missing project, every repo failing detection, changeset validation, or storage failures.
    pub async fn onboard(
        &self,
        project: ProjectId,
        started_by: ChangeAuthor,
    ) -> AppResult<Onboarding> {
        let loaded = load_project(&self.deps, project).await?;
        let (findings, skipped) = self.detect_repos(loaded.repos()).await;
        if findings.is_empty() {
            return Err(AppError::Runtime(
                "onboarding detection failed for every repository".into(),
            ));
        }
        let built = build_items(self.files.as_ref(), loaded.repos(), &findings).await;
        let reason = format!(
            "onboarding started by {}",
            self.started_by_label(&started_by).await
        );
        let sheet = self
            .changesets
            .propose(project, ChangeAuthor::System, reason, built.kinds)
            .await?;
        self.onboarding.save(sheet.id(), project, &findings).await?;
        let body = coordinator_note(
            sheet.id(),
            findings.len(),
            skipped.len(),
            &skipped,
            built.rules,
            built.secret_files,
            built.dropped_keys,
        );
        note_coordinator(
            self.deps.agents.as_ref(),
            self.notes.as_ref(),
            project,
            body,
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
        (findings, skipped)
    }

    async fn started_by_label(&self, started_by: &ChangeAuthor) -> String {
        match started_by {
            ChangeAuthor::User => "user".into(),
            ChangeAuthor::Client { name } => format!("client {name}"),
            ChangeAuthor::System => "system".into(),
            ChangeAuthor::Agent { agent } => match self.deps.agents.get(*agent).await {
                Ok(Some(row)) => format!("agent {}", row.name().as_str()),
                _ => format!("agent {agent}"),
            },
        }
    }
}

fn coordinator_note(
    id: ChangesetId,
    repos: usize,
    skipped_count: usize,
    skipped: &[String],
    rules: usize,
    secret_files: usize,
    dropped_keys: usize,
) -> String {
    let mut text = format!(
        "onboarding {id}: {repos} repos ({skipped_count} skipped), {rules} rules proposed, {secret_files} secret files waiting for approval — call get_onboarding_findings({id}) and propose roles, models and checks with propose_settings_change"
    );
    if !skipped.is_empty() {
        let _ = write!(text, ". skipped: {}", skipped.join(", "));
    }
    if dropped_keys > 0 {
        let _ = write!(text, ". {dropped_keys} invalid secret keys dropped");
    }
    let _ = write!(
        text,
        "\n\n{}",
        crate::prompts::ONBOARDING.replace("<id>", &id.to_string())
    );
    text
}
