//! Project create/list/get/delete use cases.

use crate::{AppError, AppEvent, AppResult, Deps};
use kas_domain::{Project, ProjectId, ProjectName, Repo, RepoId, RepoName};
use std::fs;
use std::path::{Path, PathBuf};

/// Creates and manages projects, validating git repository paths.
pub struct ProjectService {
    deps: Deps,
}

impl ProjectService {
    /// Builds a service over the shared dependency bundle.
    #[must_use]
    pub fn new(deps: Deps) -> Self {
        Self { deps }
    }

    /// Creates a project with one repo named `main` at `repo_path`.
    ///
    /// Validates that `repo_path` is a git working copy (`.git` exists, or the path itself is a
    /// `.git` directory). Default branch is read from `.git/HEAD` when cheap, otherwise `"main"`.
    ///
    /// # Errors
    /// Returns [`AppError::Runtime`] when the path is missing or not a git repo,
    /// [`AppError::Domain`] when names fail validation, or storage failures from the repo.
    pub async fn create(&self, name: ProjectName, repo_path: PathBuf) -> AppResult<Project> {
        ensure_git_repo(&repo_path)?;
        let project_id = ProjectId::from_uuid(self.deps.ids.next_uuid());
        let repo_id = RepoId::from_uuid(self.deps.ids.next_uuid());
        let created_at = self.deps.clock.now();
        let default_branch = detect_default_branch(&repo_path);
        let repo_name = RepoName::new("main")?;
        let repo = Repo::new(
            repo_id,
            project_id,
            repo_name,
            repo_path,
            default_branch,
            None,
            Vec::new(),
        )?;
        let mut project = Project::new(project_id, name, created_at);
        project.set_repos(vec![repo])?;
        self.deps.projects.save(&project).await?;
        self.deps.bus.publish(AppEvent::ProjectSaved {
            project: project.clone(),
        });
        Ok(project)
    }

    /// Lists all projects ordered by creation time.
    ///
    /// # Errors
    /// Returns storage failures from the project repository.
    pub async fn list(&self) -> AppResult<Vec<Project>> {
        self.deps.projects.list().await
    }

    /// Loads a project by id.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, or storage failures.
    pub async fn get(&self, id: ProjectId) -> AppResult<Project> {
        self.deps
            .projects
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "project",
                id: id.to_string(),
            })
    }

    /// Deletes a project by id.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, or storage failures.
    pub async fn delete(&self, id: ProjectId) -> AppResult<()> {
        self.deps.projects.delete(id).await?;
        self.deps.bus.publish(AppEvent::ProjectDeleted { id });
        Ok(())
    }
}

fn ensure_git_repo(repo_path: &Path) -> AppResult<()> {
    if !repo_path.exists() {
        return Err(AppError::Runtime(format!(
            "path does not exist: {}",
            repo_path.display()
        )));
    }
    if is_git_repo(repo_path) {
        return Ok(());
    }
    Err(AppError::Runtime(format!(
        "path is not a git repository: {}",
        repo_path.display()
    )))
}

fn is_git_repo(repo_path: &Path) -> bool {
    if repo_path.join(".git").exists() {
        return true;
    }
    repo_path.is_dir() && repo_path.file_name().is_some_and(|name| name == ".git")
}

fn detect_default_branch(repo_path: &Path) -> String {
    let head_path = git_head_path(repo_path);
    let Ok(contents) = fs::read_to_string(&head_path) else {
        return "main".into();
    };
    parse_head_branch(&contents).unwrap_or_else(|| "main".into())
}

fn git_head_path(repo_path: &Path) -> PathBuf {
    let dot_git = repo_path.join(".git");
    if dot_git.is_dir() {
        return dot_git.join("HEAD");
    }
    if repo_path.is_dir() && repo_path.file_name().is_some_and(|name| name == ".git") {
        return repo_path.join("HEAD");
    }
    // `.git` as a file (worktree) is not parsed cheaply.
    PathBuf::from("")
}

fn parse_head_branch(contents: &str) -> Option<String> {
    let line = contents.lines().next()?.trim();
    let prefix = "ref: refs/heads/";
    let branch = line.strip_prefix(prefix)?.trim();
    if branch.is_empty() {
        return None;
    }
    Some(branch.to_owned())
}
