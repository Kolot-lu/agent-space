//! Writing projects into a `.agentspace` file.

use super::DataService;
use super::types::{ArchiveDeps, ExportReport, ExportRequest, ExportSelection, ProjectExport};
use crate::ports::{ArchivePlan, ArchiveProject, CancelFlag, ProgressFn};
use crate::services::tooling::project_skills_root;
use crate::{AppError, AppResult};
use kas_domain::{Project, ProjectId};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

impl DataService {
    /// Writes the selected projects into `request.path`.
    ///
    /// Rows stream from the database into the file; the file appears under its
    /// final name only after the manifest is written.
    ///
    /// # Errors
    /// [`AppError::Validation`] for an empty selection or an existing target;
    /// [`AppError::NotFound`] for an unknown project; store or I/O failures.
    pub async fn export(
        &self,
        request: ExportRequest,
        progress: ProgressFn<'_>,
    ) -> AppResult<ExportReport> {
        self.export_cancellable(request, progress, &CancelFlag::default())
            .await
    }

    /// [`DataService::export`] that stops once `cancel` is set. The partial file is
    /// removed only after the writer has returned.
    ///
    /// # Errors
    /// As [`DataService::export`], plus [`AppError::Cancelled`].
    pub async fn export_cancellable(
        &self,
        request: ExportRequest,
        progress: ProgressFn<'_>,
        cancel: &CancelFlag,
    ) -> AppResult<ExportReport> {
        let deps = self.archive_deps()?;
        if request.path.exists() {
            return Err(AppError::Validation(format!(
                "{} already exists",
                request.path.display()
            )));
        }
        let projects = self.select_projects(&request.projects).await?;
        if projects.is_empty() {
            return Err(AppError::Validation("no projects to export".to_owned()));
        }
        let part = part_path(&request.path);
        let plan = ArchivePlan {
            path: part.clone(),
            projects: archive_projects(deps, &projects).await?,
            options: request.options,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            exported_at: now_rfc3339()?,
            source: deps.origin.clone(),
        };
        let manifest = match deps.sink.write_cancellable(&plan, progress, cancel).await {
            Ok(manifest) => manifest,
            Err(err) => {
                let _ = std::fs::remove_file(&part);
                return Err(err);
            }
        };
        std::fs::rename(&part, &request.path).map_err(|err| {
            let _ = std::fs::remove_file(&part);
            AppError::Runtime(format!("finish {}: {err}", request.path.display()))
        })?;
        let size_bytes = std::fs::metadata(&request.path).map_or(0, |meta| meta.len());
        Ok(ExportReport {
            path: request.path,
            size_bytes,
            projects: manifest
                .projects
                .into_iter()
                .zip(projects)
                .map(|(entry, project)| ProjectExport {
                    id: project.id(),
                    name: entry.name,
                    rows: entry
                        .entities
                        .into_iter()
                        .map(|(file, entity)| (file, entity.rows))
                        .collect(),
                })
                .collect(),
        })
    }

    /// Id and name of every project on this device, for choosing what to export.
    ///
    /// # Errors
    /// Propagates store failures.
    pub async fn project_refs(&self) -> AppResult<Vec<(ProjectId, String)>> {
        Ok(self
            .projects
            .list()
            .await?
            .iter()
            .map(|project| (project.id(), project.name().as_str().to_owned()))
            .collect())
    }

    async fn select_projects(&self, selection: &ExportSelection) -> AppResult<Vec<Project>> {
        match selection {
            ExportSelection::All => self.projects.list().await,
            ExportSelection::Projects(ids) => {
                let mut found = Vec::with_capacity(ids.len());
                for id in ids {
                    let project =
                        self.projects
                            .get(*id)
                            .await?
                            .ok_or_else(|| AppError::NotFound {
                                entity: "project",
                                id: id.to_string(),
                            })?;
                    if found.iter().all(|seen: &Project| seen.id() != project.id()) {
                        found.push(project);
                    }
                }
                Ok(found)
            }
        }
    }

    pub(super) fn archive_deps(&self) -> AppResult<&ArchiveDeps> {
        self.archive
            .get()
            .ok_or_else(|| AppError::Runtime("project archive is not available".to_owned()))
    }
}

async fn archive_projects(
    deps: &ArchiveDeps,
    projects: &[Project],
) -> AppResult<Vec<ArchiveProject>> {
    let mut out = Vec::with_capacity(projects.len());
    for project in projects {
        let redactor = match &deps.redaction {
            Some(redaction) => Some(redaction.ensure(project.id()).await?),
            None => None,
        };
        out.push(ArchiveProject {
            id: project.id(),
            name: project.name().as_str().to_owned(),
            redactor,
            skills_root: Some(project_skills_root(project.root())),
        });
    }
    Ok(out)
}

fn part_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

fn now_rfc3339() -> AppResult<String> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|err| AppError::Runtime(format!("format export time: {err}")))
}
