//! Add and remove repositories, and git status of each repo.

use super::ProjectService;
use super::naming::{RepoNameSeed, slugify, unique_repo_name};
use crate::ports::RepoGitStatus;
use crate::{AppError, AppResult};
use kas_domain::{Project, ProjectId, Repo, RepoId, plain_path};
use std::collections::HashSet;
use std::path::Path;

impl ProjectService {
    /// Adds a git repository that may live outside the project root.
    ///
    /// # Errors
    /// Validation when the path is not a git repo, already-exists when the path or name
    /// is taken, not-found when the project is missing, or storage failures.
    pub async fn add_repo(&self, project: ProjectId, path: &Path) -> AppResult<Project> {
        let mut loaded = self.get(project).await?;
        let scan = self.deps.folder_scanner.scan(path).await?;
        if !scan.root_is_repo {
            return Err(AppError::Validation(format!(
                "{} is not a git repository",
                scan.root.display()
            )));
        }
        if loaded
            .repos()
            .iter()
            .any(|repo| plain_path(repo.path()) == plain_path(&scan.root))
        {
            return Err(AppError::AlreadyExists {
                entity: "repo",
                id: scan.root.display().to_string(),
            });
        }
        let detected = scan
            .repos
            .iter()
            .find(|item| plain_path(&item.path) == plain_path(&scan.root))
            .ok_or_else(|| {
                AppError::Validation(format!("{} is not a git repository", scan.root.display()))
            })?;
        let folder = scan
            .root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("repo");
        let mut used: HashSet<String> = loaded
            .repos()
            .iter()
            .map(|repo| repo.name().as_str().to_owned())
            .collect();
        if used.contains(&slugify(folder)) {
            return Err(AppError::AlreadyExists {
                entity: "repo",
                id: slugify(folder),
            });
        }
        let name = unique_repo_name(&RepoNameSeed::Folder(folder), &mut used)?;
        let branch = detected
            .default_branch
            .clone()
            .unwrap_or_else(|| "main".into());
        let repo = Repo::new(
            RepoId::from_uuid(self.deps.ids.next_uuid()),
            project,
            name,
            detected.path.clone(),
            branch,
            detected.remote.clone(),
            Vec::new(),
        )?;
        let mut repos = loaded.repos().to_vec();
        repos.push(repo);
        if !repos.iter().any(Repo::is_primary)
            && let Some(first) = repos.first_mut()
        {
            first.set_primary(true);
        }
        loaded.set_repos(repos)?;
        self.save_and_publish(loaded).await
    }

    /// Removes a repository from the project. Files on disk are left in place.
    ///
    /// # Errors
    /// Validation when it is the last repo or agents still hold a checkout,
    /// not-found when the project or repo is missing, or storage failures.
    pub async fn remove_repo(&self, project: ProjectId, repo: RepoId) -> AppResult<Project> {
        let mut loaded = self.get(project).await?;
        if loaded.repos().len() <= 1 {
            return Err(AppError::Validation(
                "cannot remove the last repository of a project".into(),
            ));
        }
        if loaded.repos().iter().all(|item| item.id() != repo) {
            return Err(AppError::NotFound {
                entity: "repo",
                id: repo.to_string(),
            });
        }
        let holders = checkout_holders(self, project, repo).await?;
        if !holders.is_empty() {
            return Err(AppError::Validation(format!(
                "cannot remove the repository while agents have a checkout there: {}",
                holders.join(", ")
            )));
        }
        let was_primary = loaded
            .repos()
            .iter()
            .any(|item| item.id() == repo && item.is_primary());
        let mut repos: Vec<Repo> = loaded
            .repos()
            .iter()
            .filter(|item| item.id() != repo)
            .cloned()
            .collect();
        if was_primary && let Some(first) = repos.first_mut() {
            first.set_primary(true);
        }
        loaded.set_repos(repos)?;
        self.save_and_publish(loaded).await
    }

    /// Dirty file count and ahead/behind for every repo. No network fetch.
    ///
    /// # Errors
    /// Missing project or git failures.
    pub async fn repo_statuses(
        &self,
        project: ProjectId,
    ) -> AppResult<Vec<(RepoId, RepoGitStatus)>> {
        let loaded = self.get(project).await?;
        let mut out = Vec::with_capacity(loaded.repos().len());
        for repo in loaded.repos() {
            out.push((
                repo.id(),
                self.deps.workspace.repo_status(repo.path()).await?,
            ));
        }
        Ok(out)
    }
}

impl ProjectService {
    pub(super) async fn keep_manual_repos(
        &self,
        previous: &[Repo],
        scanned: &mut Vec<Repo>,
        root: &Path,
    ) -> AppResult<()> {
        let scanned_paths: HashSet<_> =
            scanned.iter().map(|repo| plain_path(repo.path())).collect();
        let root = plain_path(root);
        for old in previous {
            let path = plain_path(old.path());
            if scanned_paths.contains(&path) || path.starts_with(&root) {
                continue;
            }
            let Ok(scan) = self.deps.folder_scanner.scan(old.path()).await else {
                continue;
            };
            if scan.root_is_repo {
                scanned.push(old.clone());
            }
        }
        if !scanned.iter().any(Repo::is_primary)
            && let Some(first) = scanned.first_mut()
        {
            first.set_primary(true);
        }
        Ok(())
    }
}

async fn checkout_holders(
    service: &ProjectService,
    project: ProjectId,
    repo: RepoId,
) -> AppResult<Vec<String>> {
    let agents = service.deps.agents.list_by_project(project).await?;
    Ok(agents
        .into_iter()
        .filter(|agent| {
            agent
                .workspace()
                .is_some_and(|workspace| workspace.checkout_of(repo).is_some())
        })
        .map(|agent| agent.name().as_str().to_owned())
        .collect())
}
