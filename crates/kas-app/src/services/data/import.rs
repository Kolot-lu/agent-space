//! Writing an archive into the database: the real import.

use super::choices::{
    ImportChoice, ImportMode, ImportProgress, ImportProgressFn, ImportReport, ImportRequest,
    ProjectImportReport, ProjectOutcome,
};
use super::import_repos::{ResolvedRepos, resolve};
use super::{DataService, is_restore_blocking};
use crate::events::AppEvent;
use crate::ports::{
    ArchiveManifest, ManifestProject, ProjectImportPlan, UnpackedArchive, WriteMode,
};
use crate::{AppError, AppResult};
use kas_domain::ProjectId;

impl DataService {
    /// Imports the archive at `request.path` as chosen per project.
    ///
    /// The archive is unpacked safely and every checksum is verified first. A database
    /// backup is taken before the first write. Each project is written in one transaction;
    /// a failed project is reported and leaves nothing behind, the others still import.
    /// Imported projects are announced so the code index rebuilds.
    ///
    /// # Errors
    /// [`AppError::Validation`] for refused archives, checksum mismatches, choices for
    /// projects the archive does not hold, and archives that are not project archives;
    /// backup and I/O failures.
    pub async fn import(&self, request: ImportRequest) -> AppResult<ImportReport> {
        self.import_with_progress(request, &|_| {}).await
    }

    /// [`DataService::import`] that reports how many of the projects it will write
    /// are done: once with `done == 0` before the first write, then after each project.
    ///
    /// # Errors
    /// As [`DataService::import`].
    pub async fn import_with_progress(
        &self,
        request: ImportRequest,
        progress: ImportProgressFn<'_>,
    ) -> AppResult<ImportReport> {
        let deps = self.archive_deps()?;
        let unpacked = deps.unpacker.unpack(&request.path).await?;
        let manifest = deps.source.read_manifest(unpacked.dir()).await?;
        deps.source.verify(unpacked.dir(), &manifest).await?;
        if manifest.kind != "projects" {
            return Err(AppError::Validation(
                "this archive is a template, not a project archive".to_owned(),
            ));
        }
        check_choices(&manifest, &request.per_project)?;
        let writes = request
            .per_project
            .iter()
            .any(|choice| choice.mode != ImportMode::Skip);
        let backup = if writes {
            Some(self.create().await?.name)
        } else {
            None
        };
        let writing = request
            .per_project
            .iter()
            .filter(|choice| choice.mode != ImportMode::Skip)
            .count();
        let total = u32::try_from(writing).unwrap_or(u32::MAX);
        let mut done = 0;
        progress(ImportProgress { done, total });
        let mut projects = Vec::with_capacity(manifest.projects.len());
        let mut index_queued = Vec::new();
        for entry in &manifest.projects {
            let choice = request
                .per_project
                .iter()
                .find(|choice| choice.project.to_string() == entry.id);
            let report = match choice {
                Some(choice) if choice.mode != ImportMode::Skip => {
                    self.import_one(&unpacked, &manifest, entry, choice).await
                }
                _ => skipped(entry, choice),
            };
            if let ProjectOutcome::Imported { project, .. } = &report.outcome {
                self.announce(*project, &mut index_queued).await;
            }
            if report.outcome != ProjectOutcome::Skipped {
                done += 1;
                progress(ImportProgress { done, total });
            }
            projects.push(report);
        }
        Ok(ImportReport {
            backup,
            projects,
            index_queued,
        })
    }

    async fn import_one(
        &self,
        unpacked: &UnpackedArchive,
        manifest: &ArchiveManifest,
        entry: &ManifestProject,
        choice: &ImportChoice,
    ) -> ProjectImportReport {
        let mut report = skipped(entry, Some(choice));
        match self.write_project(unpacked, manifest, entry, choice).await {
            Ok((outcome, repos, secrets_missing, warnings)) => {
                report.outcome = outcome;
                report.repos = repos;
                report.secrets_missing = secrets_missing;
                report.warnings = warnings;
            }
            Err(err) => report.outcome = ProjectOutcome::Failed(err.to_string()),
        }
        report
    }

    async fn write_project(
        &self,
        unpacked: &UnpackedArchive,
        manifest: &ArchiveManifest,
        entry: &ManifestProject,
        choice: &ImportChoice,
    ) -> AppResult<Written> {
        let deps = self.archive_deps()?;
        let scan = deps.source.scan_project(unpacked.dir(), entry).await?;
        let mode = write_mode(choice.mode)?;
        self.guard_replace(choice).await?;
        let existing = self.projects.get(choice.project).await?;
        let resolved = if mode == WriteMode::Merge && existing.is_some() {
            merged_repos()
        } else {
            resolve(
                &scan.project,
                &choice.repos,
                deps.scanner.as_ref(),
                deps.cloner.as_ref(),
            )
            .await?
        };
        let plan = ProjectImportPlan {
            mode,
            repos: resolved.placements,
            options: manifest.options,
        };
        let done = deps
            .importer
            .import_project(unpacked.dir(), entry, &plan)
            .await?;
        let mut warnings = resolved.warnings;
        warnings.extend(done.warnings);
        Ok((
            ProjectOutcome::Imported {
                project: done.project,
                inserted: done.inserted,
                kept: done.kept,
            },
            resolved.reports,
            done.secrets_missing.into_iter().collect(),
            warnings,
        ))
    }

    /// Replace never runs over a project with live agents.
    async fn guard_replace(&self, choice: &ImportChoice) -> AppResult<()> {
        if choice.mode != ImportMode::Replace {
            return Ok(());
        }
        let agents = self.agents.list_by_project(choice.project).await?;
        if agents
            .iter()
            .any(|agent| is_restore_blocking(agent.status()))
        {
            return Err(AppError::Validation(
                "pause or stop the project's agents before replacing it".to_owned(),
            ));
        }
        Ok(())
    }

    async fn announce(&self, project: ProjectId, queued: &mut Vec<ProjectId>) {
        let Some(bus) = self.archive.get().and_then(|deps| deps.bus.as_ref()) else {
            return;
        };
        if let Ok(Some(saved)) = self.projects.get(project).await {
            bus.publish(AppEvent::ProjectSaved { project: saved });
            queued.push(project);
        }
    }
}

type Written = (
    ProjectOutcome,
    Vec<super::choices::RepoReport>,
    Vec<String>,
    Vec<String>,
);

/// Merging into a project that exists keeps its own repos.
fn merged_repos() -> ResolvedRepos {
    ResolvedRepos {
        placements: Vec::new(),
        reports: Vec::new(),
        warnings: vec!["repos of the existing project were kept as they are".to_owned()],
    }
}

fn write_mode(mode: ImportMode) -> AppResult<WriteMode> {
    match mode {
        ImportMode::Merge => Ok(WriteMode::Merge),
        ImportMode::Copy => Ok(WriteMode::Copy),
        ImportMode::Replace => Ok(WriteMode::Replace),
        ImportMode::Skip => Err(AppError::Validation("skipped project".to_owned())),
    }
}

fn skipped(entry: &ManifestProject, choice: Option<&ImportChoice>) -> ProjectImportReport {
    ProjectImportReport {
        source: entry.id.clone(),
        name: entry.name.clone(),
        mode: choice.map_or(ImportMode::Skip, |choice| choice.mode),
        outcome: ProjectOutcome::Skipped,
        repos: Vec::new(),
        secrets_missing: Vec::new(),
        warnings: Vec::new(),
    }
}

fn check_choices(manifest: &ArchiveManifest, choices: &[ImportChoice]) -> AppResult<()> {
    for choice in choices {
        let id = choice.project.to_string();
        if manifest.projects.iter().all(|entry| entry.id != id) {
            return Err(AppError::Validation(format!(
                "the archive has no project {id}"
            )));
        }
    }
    Ok(())
}
