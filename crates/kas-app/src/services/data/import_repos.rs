//! Finds or clones the repos of an archived project on this device.

use super::choices::{RepoChoice, RepoOutcome, RepoReport, RepoSelection};
use crate::ports::{FolderScanner, RepoCloner, RepoPlacement};
use crate::{AppError, AppResult};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Placements and per-repo results for one project.
pub(super) struct ResolvedRepos {
    pub(super) placements: Vec<RepoPlacement>,
    pub(super) reports: Vec<RepoReport>,
    pub(super) warnings: Vec<String>,
}

/// A repo as written in `project.json`.
struct ArchivedRepo {
    name: String,
    remote: Option<String>,
    original_path: Option<PathBuf>,
}

/// Resolves every repo of `project` (the `project.json` value) through `selections`.
pub(super) async fn resolve(
    project: &Value,
    selections: &[RepoSelection],
    scanner: &dyn FolderScanner,
    cloner: &dyn RepoCloner,
) -> AppResult<ResolvedRepos> {
    let mut out = ResolvedRepos {
        placements: Vec::new(),
        reports: Vec::new(),
        warnings: Vec::new(),
    };
    for repo in archived_repos(project) {
        let selected = selections.iter().find(|item| item.repo == repo.name);
        let (path, outcome) = match selected {
            Some(item) => explicit(&repo, item, scanner, cloner).await?,
            None => detected(&repo, scanner, &mut out.warnings).await,
        };
        out.placements.push(RepoPlacement {
            name: repo.name.clone(),
            path,
        });
        out.reports.push(RepoReport {
            name: repo.name,
            outcome,
        });
    }
    for item in selections {
        if out.placements.iter().all(|placed| placed.name != item.repo) {
            out.warnings.push(format!(
                "repo choice for unknown repo `{}` ignored",
                item.repo
            ));
        }
    }
    Ok(out)
}

async fn explicit(
    repo: &ArchivedRepo,
    item: &RepoSelection,
    scanner: &dyn FolderScanner,
    cloner: &dyn RepoCloner,
) -> AppResult<(Option<PathBuf>, RepoOutcome)> {
    match &item.choice {
        RepoChoice::Skip => Ok((None, RepoOutcome::Missing)),
        RepoChoice::UseFolder(path) => {
            let remote = local_remote(scanner, path).await?;
            if !remotes_match(repo.remote.as_deref(), remote.as_deref()) && !item.confirm_mismatch {
                return Err(AppError::Validation(format!(
                    "{} has remote {} but the archive has {}; confirm to use it anyway",
                    path.display(),
                    remote.as_deref().unwrap_or("none"),
                    repo.remote.as_deref().unwrap_or("none"),
                )));
            }
            Ok((Some(path.clone()), RepoOutcome::Linked(path.clone())))
        }
        RepoChoice::Clone { url, into } => {
            cloner.clone_repo(url, into).await?;
            Ok((Some(into.clone()), RepoOutcome::Cloned(into.clone())))
        }
    }
}

/// No choice given: reuse the archived folder when it is already the same repo here.
async fn detected(
    repo: &ArchivedRepo,
    scanner: &dyn FolderScanner,
    warnings: &mut Vec<String>,
) -> (Option<PathBuf>, RepoOutcome) {
    if let Some(path) = &repo.original_path
        && let Ok(remote) = local_remote(scanner, path).await
        && remotes_match(repo.remote.as_deref(), remote.as_deref())
    {
        return (Some(path.clone()), RepoOutcome::Linked(path.clone()));
    }
    warnings.push(format!("repo `{}` is missing on this device", repo.name));
    (None, RepoOutcome::Missing)
}

/// Origin URL of the git repo at `path`.
///
/// # Errors
/// Validation when `path` is not the root of a git working copy.
async fn local_remote(scanner: &dyn FolderScanner, path: &Path) -> AppResult<Option<String>> {
    let scan = scanner.scan(path).await?;
    let root = scan.repos.into_iter().find(|repo| repo.path == scan.root);
    match (scan.root_is_repo, root) {
        (true, Some(repo)) => Ok(repo.remote),
        _ => Err(AppError::Validation(format!(
            "{} is not a git repository",
            path.display()
        ))),
    }
}

fn remotes_match(archived: Option<&str>, local: Option<&str>) -> bool {
    match (archived, local) {
        (None, _) => true,
        (Some(left), Some(right)) => normalize(left) == normalize(right),
        (Some(_), None) => false,
    }
}

fn normalize(url: &str) -> &str {
    url.trim().trim_end_matches('/').trim_end_matches(".git")
}

fn archived_repos(project: &Value) -> Vec<ArchivedRepo> {
    let Some(list) = project.get("repos").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|repo| {
            let text = |key: &str| repo.get(key).and_then(Value::as_str).map(str::to_owned);
            Some(ArchivedRepo {
                name: text("name")?,
                remote: text("remote"),
                original_path: text("original_path")
                    .filter(|path| !path.is_empty())
                    .map(PathBuf::from),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_match_ignores_git_suffix_and_trailing_slash() {
        assert!(remotes_match(
            Some("https://h/a/b.git"),
            Some("https://h/a/b")
        ));
        assert!(remotes_match(
            Some("https://h/a/b/"),
            Some("https://h/a/b.git")
        ));
        assert!(!remotes_match(Some("https://h/a/b"), Some("https://h/a/c")));
        assert!(!remotes_match(Some("https://h/a/b"), None));
        assert!(remotes_match(None, Some("https://h/a/b")));
    }
}
