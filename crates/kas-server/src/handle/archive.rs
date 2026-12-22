//! Project archive UI commands: export (one at a time, cancellable), inspect and import.

use super::{Handler, done, failure};
use crate::mapping;
use kas_app::ports::CancelFlag;
use kas_app::services::{ExportRequest, ExportSelection, ImportProgress, ImportRequest};
use kas_app::{AppError, AppEvent};
use kas_domain::ProjectId;
use kas_protocol::{ApiError, ArchiveOptions, CommandOutput, ErrorCode, ImportChoice, Outcome};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Unwraps a mapping result or returns it as a failed outcome.
macro_rules! try_out {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(error) => return Outcome::Failure { error },
        }
    };
}

/// The export that is running on this daemon, if any. Shared by every UI connection.
#[derive(Default)]
pub(crate) struct ArchiveJobs {
    export: Mutex<Option<CancelFlag>>,
}

impl ArchiveJobs {
    fn begin_export(self: &Arc<Self>) -> Option<ExportSlot> {
        let mut running = self.export.lock().unwrap_or_else(PoisonError::into_inner);
        if running.is_some() {
            return None;
        }
        let cancel = CancelFlag::new();
        *running = Some(cancel.clone());
        Some(ExportSlot {
            jobs: Arc::clone(self),
            cancel,
        })
    }

    fn cancel_export(&self) {
        let running = self.export.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cancel) = running.as_ref() {
            cancel.cancel();
        }
    }
}

/// Holds the single export slot; frees it when dropped.
struct ExportSlot {
    jobs: Arc<ArchiveJobs>,
    cancel: CancelFlag,
}

impl Drop for ExportSlot {
    fn drop(&mut self) {
        let mut running = self
            .jobs
            .export
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *running = None;
    }
}

impl Handler {
    pub(super) async fn export_projects(
        &self,
        projects: Vec<kas_protocol::ProjectId>,
        options: ArchiveOptions,
        path: String,
    ) -> Outcome {
        let path = try_out!(absolute(&path));
        let ids = try_out!(parse_projects(&projects));
        let Some(slot) = self.archive_jobs.begin_export() else {
            return refusal(ErrorCode::Busy, "another export is already running");
        };
        let order = match self.export_order(&ids).await {
            Ok(order) => order,
            Err(err) => return failure(err),
        };
        let part = part_path(&path);
        let request = ExportRequest {
            projects: ExportSelection::Projects(ids),
            options: mapping::archive_options_in(options),
            path,
        };
        let bus = Arc::clone(&self.deps.bus);
        let total = u32::try_from(order.len()).unwrap_or(u32::MAX);
        let progress = |event: kas_app::ports::ExportProgress| {
            let (index, name) = order.get(&event.project).cloned().unwrap_or_default();
            let bytes = std::fs::metadata(&part).map_or(0, |meta| meta.len());
            bus.publish(AppEvent::ExportProgress {
                project: event.project,
                name,
                index,
                total,
                entity: event.entity,
                rows: event.rows,
                bytes,
            });
        };
        let result = self
            .data
            .export_cancellable(request, &progress, &slot.cancel)
            .await;
        match result {
            Ok(report) => Outcome::Success {
                output: CommandOutput::ExportReport {
                    report: mapping::export_report(&report),
                },
            },
            Err(err) => failure(err),
        }
    }

    /// 1-based position and name of each project, in export order.
    async fn export_order(
        &self,
        ids: &[ProjectId],
    ) -> Result<HashMap<ProjectId, (u32, String)>, AppError> {
        let names: HashMap<ProjectId, String> =
            self.data.project_refs().await?.into_iter().collect();
        let mut order = HashMap::new();
        for id in ids {
            let position = u32::try_from(order.len() + 1).unwrap_or(u32::MAX);
            let name = names.get(id).cloned().unwrap_or_default();
            order.entry(*id).or_insert((position, name));
        }
        Ok(order)
    }

    pub(super) fn cancel_export(&self) -> Outcome {
        self.archive_jobs.cancel_export();
        done()
    }

    pub(super) async fn inspect_archive(&self, path: String) -> Outcome {
        let path = try_out!(absolute(&path));
        match self.data.inspect_archive(&path).await {
            Ok(preview) => {
                let size = std::fs::metadata(&path).map_or(0, |meta| meta.len());
                Outcome::Success {
                    output: CommandOutput::ArchivePreview {
                        preview: mapping::archive_preview(&preview, size),
                    },
                }
            }
            Err(err) => failure(err),
        }
    }

    pub(super) async fn import_archive(&self, path: String, choices: Vec<ImportChoice>) -> Outcome {
        let path = try_out!(absolute(&path));
        let per_project = try_out!(mapping::archive_choices_in(&choices));
        let bus = Arc::clone(&self.deps.bus);
        let progress = |progress: ImportProgress| {
            bus.publish(AppEvent::ImportProgress {
                done: progress.done,
                total: progress.total,
            });
        };
        let result = self
            .data
            .import_with_progress(ImportRequest { path, per_project }, &progress)
            .await;
        match result {
            Ok(report) => Outcome::Success {
                output: CommandOutput::ImportReport {
                    report: mapping::import_report(&report),
                },
            },
            Err(err) => failure(err),
        }
    }
}

fn refusal(code: ErrorCode, message: &str) -> Outcome {
    Outcome::Failure {
        error: ApiError {
            code,
            message: message.to_owned(),
        },
    }
}

fn absolute(path: &str) -> Result<PathBuf, ApiError> {
    let path = Path::new(path);
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Err(ApiError {
            code: ErrorCode::BadRequest,
            message: "the path must be absolute on the daemon machine".to_owned(),
        })
    }
}

fn parse_projects(projects: &[kas_protocol::ProjectId]) -> Result<Vec<ProjectId>, ApiError> {
    if projects.is_empty() {
        return Err(ApiError {
            code: ErrorCode::BadRequest,
            message: "choose at least one project to export".to_owned(),
        });
    }
    projects.iter().map(mapping::parse_project_id).collect()
}

/// Where the writer puts the file until the export is complete.
fn part_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}
