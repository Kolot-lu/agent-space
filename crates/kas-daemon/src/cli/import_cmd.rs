//! `kas import` — headless archive import (no running daemon needed).

use super::export_cmd::{fail, finish, print_preview, service};
use kas_app::{
    ArchivePreview, DataService, ImportChoice, ImportMode, ImportReport, ImportRequest,
    ProjectOutcome, RepoChoice, RepoOutcome, RepoSelection,
};
use kas_domain::ProjectId;
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

/// Arguments of `kas import`.
#[derive(Debug, Clone)]
pub struct ImportCliArgs {
    /// Data directory holding `kas.db`.
    pub data_dir: Option<PathBuf>,
    /// Archive to read.
    pub file: PathBuf,
    /// Print the preview and change nothing.
    pub dry_run: bool,
    /// How every project of the archive is written.
    pub mode: Option<ImportMode>,
    /// Repo decisions: `name=path`, `name=clone:<dir>` or `name=skip`.
    pub repos: Vec<String>,
    /// Accept folders whose remote differs from the archived one.
    pub confirm_mismatch: bool,
}

/// Runs `kas import`.
pub async fn run_import(args: ImportCliArgs) -> ExitCode {
    finish(run_import_io(args, &mut io::stdout(), &mut io::stderr()).await)
}

/// `kas import` with explicit streams.
///
/// # Errors
/// Exit code 2 after writing the message to `err`; 1 when a project failed to import.
pub async fn run_import_io(
    args: ImportCliArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), u8> {
    let data = service(Option::clone(&args.data_dir), err)?;
    let preview = data
        .inspect_archive(&args.file)
        .await
        .map_err(|e| fail(err, &e))?;
    if args.dry_run {
        print_preview(&preview, out);
        return Ok(());
    }
    let Some(mode) = args.mode else {
        return Err(fail(err, &"pass --mode copy|replace|merge, or --dry-run"));
    };
    let per_project = choices(&preview, mode, &args).map_err(|e| fail(err, &e))?;
    let report = run(&data, args.file, per_project, err).await?;
    print_report(&report, out);
    if report.has_failures() {
        Err(1)
    } else {
        Ok(())
    }
}

async fn run(
    data: &DataService,
    path: PathBuf,
    per_project: Vec<ImportChoice>,
    err: &mut dyn Write,
) -> Result<ImportReport, u8> {
    data.import(ImportRequest { path, per_project })
        .await
        .map_err(|e| fail(err, &e))
}

fn choices(
    preview: &ArchivePreview,
    mode: ImportMode,
    args: &ImportCliArgs,
) -> Result<Vec<ImportChoice>, String> {
    let decisions = args
        .repos
        .iter()
        .map(|item| parse_repo(item))
        .collect::<Result<Vec<_>, _>>()?;
    preview
        .projects
        .iter()
        .map(|project| {
            let id = project
                .id
                .parse::<ProjectId>()
                .map_err(|e| format!("archive project id {}: {e}", project.id))?;
            let repos = decisions
                .iter()
                .filter_map(|(name, decision)| {
                    let repo = project.repos.iter().find(|repo| &repo.name == name)?;
                    Some(RepoSelection {
                        repo: name.clone(),
                        choice: decision.choice(name, repo.remote.as_deref()),
                        confirm_mismatch: args.confirm_mismatch,
                    })
                })
                .collect();
            Ok(ImportChoice {
                project: id,
                mode,
                repos,
            })
        })
        .collect()
}

enum Decision {
    Folder(PathBuf),
    CloneInto(PathBuf),
    Skip,
}

impl Decision {
    fn choice(&self, name: &str, remote: Option<&str>) -> RepoChoice {
        match (self, remote) {
            (Self::Folder(path), _) => RepoChoice::UseFolder(path.clone()),
            (Self::CloneInto(dir), Some(url)) => RepoChoice::Clone {
                url: url.to_owned(),
                into: dir.join(name),
            },
            _ => RepoChoice::Skip,
        }
    }
}

fn parse_repo(item: &str) -> Result<(String, Decision), String> {
    let (name, rest) = item
        .split_once('=')
        .filter(|(name, rest)| !name.is_empty() && !rest.is_empty())
        .ok_or_else(|| format!("--repo `{item}`: use name=path, name=clone:<dir> or name=skip"))?;
    let decision = match rest {
        "skip" => Decision::Skip,
        other => match other.strip_prefix("clone:") {
            Some(dir) => Decision::CloneInto(PathBuf::from(dir)),
            None => Decision::Folder(PathBuf::from(other)),
        },
    };
    Ok((name.to_owned(), decision))
}

fn print_report(report: &ImportReport, out: &mut dyn Write) {
    if let Some(backup) = &report.backup {
        let _ = writeln!(out, "Backup before import: {backup}");
    }
    for project in &report.projects {
        let _ = writeln!(out, "Project {} ({})", project.name, project.source);
        match &project.outcome {
            ProjectOutcome::Imported {
                project: target,
                inserted,
                kept,
            } => {
                let added: u64 = inserted.values().sum();
                let _ = writeln!(out, "  imported as {target}: {added} rows added");
                let kept: u64 = kept.values().sum();
                if kept > 0 {
                    let _ = writeln!(out, "  {kept} rows already existed and were kept");
                }
            }
            ProjectOutcome::Skipped => {
                let _ = writeln!(out, "  skipped");
            }
            ProjectOutcome::Failed(reason) => {
                let _ = writeln!(out, "  FAILED, nothing was written: {reason}");
            }
        }
        for repo in &project.repos {
            let line = match &repo.outcome {
                RepoOutcome::Linked(path) => format!("linked {}", path.display()),
                RepoOutcome::Cloned(path) => format!("cloned into {}", path.display()),
                RepoOutcome::Missing => "missing".to_owned(),
            };
            let _ = writeln!(out, "  repo {}: {line}", repo.name);
        }
        for name in &project.secrets_missing {
            let _ = writeln!(out, "  secret needs a value: {name}");
        }
        for warning in &project.warnings {
            let _ = writeln!(out, "  note: {warning}");
        }
    }
    if report.index_queued.is_empty() {
        let _ = writeln!(
            out,
            "The code index is rebuilt the next time the daemon runs."
        );
    }
}
