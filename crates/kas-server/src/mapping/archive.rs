//! Project archive types ↔ protocol DTOs.

use super::ids::{parse_project_id, project_id_out};
use kas_app::services as app;
use kas_app::{ArchiveOptions as AppOptions, ArchiveOrigin as AppOrigin};
use kas_protocol::{self as wire, ApiError};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) fn archive_options_in(options: wire::ArchiveOptions) -> AppOptions {
    AppOptions {
        include_history: options.include_history,
        include_index: options.include_index,
        include_attachments: options.include_attachments,
    }
}

fn options_out(options: AppOptions) -> wire::ArchiveOptions {
    wire::ArchiveOptions {
        include_history: options.include_history,
        include_index: options.include_index,
        include_attachments: options.include_attachments,
    }
}

fn counts(rows: &BTreeMap<String, u64>) -> Vec<wire::EntityCount> {
    rows.iter()
        .map(|(file, rows)| wire::EntityCount {
            file: file.clone(),
            rows: *rows,
        })
        .collect()
}

fn path_out(path: &Path) -> String {
    path.display().to_string()
}

pub(crate) fn export_report(report: &app::ExportReport) -> wire::ExportReport {
    wire::ExportReport {
        path: path_out(&report.path),
        size_bytes: report.size_bytes,
        projects: report
            .projects
            .iter()
            .map(|project| wire::ExportedProject {
                id: project_id_out(project.id),
                name: project.name.clone(),
                rows: counts(&project.rows),
            })
            .collect(),
    }
}

fn origin_out(origin: &AppOrigin) -> wire::ArchiveOrigin {
    wire::ArchiveOrigin {
        device_name: origin.device_name.clone(),
        os: origin.os.clone(),
    }
}

fn project_preview(project: &app::ProjectPreview) -> wire::ProjectPreview {
    wire::ProjectPreview {
        id: project.id.clone(),
        name: project.name.clone(),
        counts: counts(&project.counts),
        id_conflict: project.id_conflict,
        name_conflict: project.name_conflict,
        repos: project
            .repos
            .iter()
            .map(|repo| wire::RepoPreview {
                name: repo.name.clone(),
                remote: repo.remote.clone(),
                original_path: repo.original_path.clone(),
                missing: repo.missing,
            })
            .collect(),
        secrets_referenced: project.secrets_referenced.clone(),
        secrets_missing: project.secrets_missing.clone(),
        upgrades: project
            .upgrades
            .iter()
            .map(|upgrade| wire::FormatUpgrade {
                file: upgrade.file.clone(),
                from: upgrade.from,
                to: upgrade.to,
            })
            .collect(),
    }
}

pub(crate) fn archive_preview(
    preview: &app::ArchivePreview,
    size_bytes: u64,
) -> wire::ArchivePreview {
    wire::ArchivePreview {
        format_version: preview.format_version,
        app_version: preview.app_version.clone(),
        exported_at: preview.exported_at.clone(),
        source: origin_out(&preview.source),
        options: options_out(preview.options),
        size_bytes,
        projects: preview.projects.iter().map(project_preview).collect(),
    }
}

fn mode_in(mode: wire::ImportMode) -> app::ImportMode {
    match mode {
        wire::ImportMode::Merge => app::ImportMode::Merge,
        wire::ImportMode::Copy => app::ImportMode::Copy,
        wire::ImportMode::Replace => app::ImportMode::Replace,
        wire::ImportMode::Skip => app::ImportMode::Skip,
    }
}

fn mode_out(mode: app::ImportMode) -> wire::ImportMode {
    match mode {
        app::ImportMode::Merge => wire::ImportMode::Merge,
        app::ImportMode::Copy => wire::ImportMode::Copy,
        app::ImportMode::Replace => wire::ImportMode::Replace,
        app::ImportMode::Skip => wire::ImportMode::Skip,
    }
}

fn repo_choice_in(choice: &wire::RepoChoice) -> app::RepoChoice {
    match choice {
        wire::RepoChoice::UseFolder { path } => app::RepoChoice::UseFolder(PathBuf::from(path)),
        wire::RepoChoice::Clone { url, into } => app::RepoChoice::Clone {
            url: url.clone(),
            into: PathBuf::from(into),
        },
        wire::RepoChoice::Skip => app::RepoChoice::Skip,
    }
}

/// Wire choices → service choices. Rejects ids that are not project UUIDs.
pub(crate) fn archive_choices_in(
    choices: &[wire::ImportChoice],
) -> Result<Vec<app::ImportChoice>, ApiError> {
    choices
        .iter()
        .map(|choice| {
            Ok(app::ImportChoice {
                project: parse_project_id(&choice.project)?,
                mode: mode_in(choice.mode),
                repos: choice
                    .repos
                    .iter()
                    .map(|repo| app::RepoSelection {
                        repo: repo.repo.clone(),
                        choice: repo_choice_in(&repo.choice),
                        confirm_mismatch: repo.confirm_mismatch,
                    })
                    .collect(),
            })
        })
        .collect()
}

fn repo_outcome(outcome: &app::RepoOutcome) -> wire::RepoOutcome {
    match outcome {
        app::RepoOutcome::Linked(path) => wire::RepoOutcome::Linked {
            path: path_out(path),
        },
        app::RepoOutcome::Cloned(path) => wire::RepoOutcome::Cloned {
            path: path_out(path),
        },
        app::RepoOutcome::Missing => wire::RepoOutcome::Missing,
    }
}

fn project_outcome(outcome: &app::ProjectOutcome) -> wire::ProjectOutcome {
    match outcome {
        app::ProjectOutcome::Imported {
            project,
            inserted,
            kept,
        } => wire::ProjectOutcome::Imported {
            project: project_id_out(*project),
            inserted: counts(inserted),
            kept: counts(kept),
        },
        app::ProjectOutcome::Skipped => wire::ProjectOutcome::Skipped,
        app::ProjectOutcome::Failed(message) => wire::ProjectOutcome::Failed {
            message: message.clone(),
        },
    }
}

pub(crate) fn import_report(report: &app::ImportReport) -> wire::ImportReport {
    wire::ImportReport {
        backup: report.backup.clone(),
        projects: report
            .projects
            .iter()
            .map(|project| wire::ProjectImportReport {
                source: project.source.clone(),
                name: project.name.clone(),
                mode: mode_out(project.mode),
                outcome: project_outcome(&project.outcome),
                repos: project
                    .repos
                    .iter()
                    .map(|repo| wire::RepoReport {
                        name: repo.name.clone(),
                        outcome: repo_outcome(&repo.outcome),
                    })
                    .collect(),
                secrets_missing: project.secrets_missing.clone(),
                warnings: project.warnings.clone(),
            })
            .collect(),
        index_queued: report
            .index_queued
            .iter()
            .copied()
            .map(project_id_out)
            .collect(),
    }
}
