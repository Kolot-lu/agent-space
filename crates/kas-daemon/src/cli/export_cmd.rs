//! `kas export` and `kas import --dry-run` — headless archive commands (no running daemon).

use crate::archive_deps::offline_data_service;
use crate::config::default_data_dir;
use kas_app::{
    ArchiveOptions, ArchivePreview, DataService, ExportReport, ExportRequest, ExportSelection,
};
use kas_domain::ProjectId;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// Arguments of `kas export`.
#[derive(Debug, Clone)]
pub struct ExportCliArgs {
    /// Data directory holding `kas.db`.
    pub data_dir: Option<PathBuf>,
    /// Project ids or names. Empty with `all` set exports every project.
    pub projects: Vec<String>,
    /// Export every project.
    pub all: bool,
    /// Optional sections.
    pub options: ArchiveOptions,
    /// Output file.
    pub output: PathBuf,
}

/// Runs `kas export`.
pub async fn run_export(args: ExportCliArgs) -> ExitCode {
    finish(run_export_io(args, &mut io::stdout(), &mut io::stderr()).await)
}

/// Runs `kas import --dry-run <file>`.
pub async fn run_import_dry_run(data_dir: Option<PathBuf>, file: PathBuf) -> ExitCode {
    finish(run_inspect_io(data_dir, file, &mut io::stdout(), &mut io::stderr()).await)
}

pub(super) fn finish(result: Result<(), u8>) -> ExitCode {
    result.map_or_else(ExitCode::from, |()| ExitCode::SUCCESS)
}

pub(super) fn service(
    data_dir: Option<PathBuf>,
    err: &mut dyn Write,
) -> Result<std::sync::Arc<DataService>, u8> {
    let dir = match data_dir {
        Some(dir) => dir,
        None => default_data_dir().map_err(|e| fail(err, &e))?,
    };
    offline_data_service(&dir).map_err(|e| fail(err, &e))
}

pub(super) fn fail(err: &mut dyn Write, message: &dyn std::fmt::Display) -> u8 {
    let _ = writeln!(err, "error: {message}");
    2
}

/// `kas export` with explicit streams; returns the process exit code on failure.
///
/// # Errors
/// Exit code 2 after writing the message to `err`.
pub async fn run_export_io(
    args: ExportCliArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), u8> {
    let data = service(args.data_dir.clone(), err)?;
    let selection = if args.all {
        ExportSelection::All
    } else {
        ExportSelection::Projects(resolve_projects(&data, &args.projects, err).await?)
    };
    let request = ExportRequest {
        projects: selection,
        options: args.options,
        path: args.output,
    };
    let progress = |_: kas_app::ExportProgress| {};
    let report = data
        .export(request, &progress)
        .await
        .map_err(|e| fail(err, &e))?;
    print_report(&report, out);
    Ok(())
}

async fn resolve_projects(
    data: &DataService,
    wanted: &[String],
    err: &mut dyn Write,
) -> Result<Vec<ProjectId>, u8> {
    if wanted.is_empty() {
        return Err(fail(err, &"pass --project <id|name> (repeatable) or --all"));
    }
    let known = data.project_refs().await.map_err(|e| fail(err, &e))?;
    wanted
        .iter()
        .map(|item| {
            known
                .iter()
                .find(|(id, name)| id.to_string() == *item || name == item)
                .map(|(id, _)| *id)
                .ok_or_else(|| fail(err, &format!("unknown project `{item}`")))
        })
        .collect()
}

fn print_report(report: &ExportReport, out: &mut dyn Write) {
    let _ = writeln!(
        out,
        "Wrote {} ({} bytes)",
        report.path.display(),
        report.size_bytes
    );
    for project in &report.projects {
        let rows: u64 = project.rows.values().sum();
        let _ = writeln!(out, "  {}  {}  {rows} rows", project.id, project.name);
    }
}

/// `kas import --dry-run` with explicit streams.
///
/// # Errors
/// Exit code 2 after writing the message to `err`.
pub async fn run_inspect_io(
    data_dir: Option<PathBuf>,
    file: PathBuf,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), u8> {
    let data = service(data_dir, err)?;
    let preview = data
        .inspect_archive(&file)
        .await
        .map_err(|e| fail(err, &e))?;
    print_preview(&preview, out);
    Ok(())
}

pub(super) fn print_preview(preview: &ArchivePreview, out: &mut dyn Write) {
    let _ = writeln!(
        out,
        "Archive v{} from {} ({}), exported {}",
        preview.format_version, preview.source.device_name, preview.source.os, preview.exported_at
    );
    for project in &preview.projects {
        let rows: u64 = project.counts.values().sum();
        let _ = writeln!(
            out,
            "Project {} ({}) — {rows} rows",
            project.name, project.id
        );
        if project.id_conflict {
            let _ = writeln!(out, "  conflict: a project with this id exists");
        } else if project.name_conflict {
            let _ = writeln!(out, "  conflict: a project with this name exists");
        }
        for repo in project.repos.iter().filter(|repo| repo.missing) {
            let _ = writeln!(out, "  repo not found here: {}", repo.name);
        }
        for name in &project.secrets_missing {
            let _ = writeln!(out, "  secret needed: {name}");
        }
        for up in &project.upgrades {
            let _ = writeln!(out, "  upgrade {} v{} -> v{}", up.file, up.from, up.to);
        }
    }
    let _ = writeln!(out, "Dry run: nothing was changed.");
}
