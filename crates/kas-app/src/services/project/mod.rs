//! Project create/list/get/delete/inspect/rescan/update use cases.

mod identity;
mod naming;

use crate::ports::FolderScan;
use crate::{AppError, AppEvent, AppResult, Deps};
use kas_domain::{
    IsolationMode, Project, ProjectDescription, ProjectIcon, ProjectId, ProjectName, Repo, RepoId,
};
use naming::{RepoNameSeed, unique_repo_name};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Who initiated a project identity edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditOrigin {
    /// Edit from the UI / user commands.
    User,
    /// Edit from the coordinator MCP tools.
    Coordinator,
}

/// Input for creating a project from any folder.
#[derive(Debug, Clone)]
pub struct NewProject {
    /// Display name.
    pub name: ProjectName,
    /// Absolute folder path (any directory; git not required).
    pub root: PathBuf,
    /// Optional short description.
    pub description: Option<ProjectDescription>,
    /// Icon; defaults to monogram when created from the protocol without one.
    pub icon: ProjectIcon,
}

/// Creates and manages projects, scanning folders for git repositories.
pub struct ProjectService {
    deps: Deps,
}

impl ProjectService {
    /// Builds a service over the shared dependency bundle.
    #[must_use]
    pub fn new(deps: Deps) -> Self {
        Self { deps }
    }

    /// Scans a folder for the new-project sheet without creating a project.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the path is missing or not a directory,
    /// or scanner/runtime failures.
    pub async fn inspect_folder(&self, path: &Path) -> AppResult<FolderScan> {
        self.deps.folder_scanner.scan(path).await
    }

    /// Creates a project from any directory, recording detected repos.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the path is missing or not a directory,
    /// [`AppError::AlreadyExists`] when another project already uses the same (canonical) root,
    /// [`AppError::Domain`] when names fail validation, or storage failures.
    pub async fn create(&self, input: NewProject) -> AppResult<Project> {
        let scan = self.deps.folder_scanner.scan(&input.root).await?;
        if let Some(existing) = self.find_by_root(&scan.root).await? {
            return Err(AppError::AlreadyExists {
                entity: "project",
                id: format!(
                    "{} ({})",
                    existing.name().as_str(),
                    existing.root().display()
                ),
            });
        }
        let project_id = ProjectId::from_uuid(self.deps.ids.next_uuid());
        let created_at = self.deps.clock.now();
        let mut project = Project::new(project_id, input.name, created_at);
        project.set_root(scan.root.clone())?;
        project.set_description(input.description);
        project.set_icon(input.icon);
        project.set_isolation(IsolationMode::InPlace);
        let repos = self.build_repos(project_id, &scan, None)?;
        project.set_repos(repos)?;
        self.save_and_publish(project).await
    }

    /// Re-scans the project folder and refreshes `repos`, keeping ids when paths match.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, validation/domain errors, or storage failures.
    pub async fn rescan(&self, id: ProjectId) -> AppResult<Project> {
        let mut project = self.get(id).await?;
        let scan = self.deps.folder_scanner.scan(project.root()).await?;
        project.set_root(scan.root.clone())?;
        let keep: HashMap<PathBuf, RepoId> = project
            .repos()
            .iter()
            .map(|repo| (repo.path().to_path_buf(), repo.id()))
            .collect();
        let repos = self.build_repos(id, &scan, Some(&keep))?;
        project.set_repos(repos)?;
        self.save_and_publish(project).await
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

    /// Deletes a project by id, clearing assets and the identity undo record.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, or storage failures.
    pub async fn delete(&self, id: ProjectId) -> AppResult<()> {
        self.deps.projects.delete(id).await?;
        self.deps.project_assets.remove_project_assets(id).await?;
        self.deps.identity_undo.clear(id).await?;
        self.deps.bus.publish(AppEvent::ProjectDeleted { id });
        Ok(())
    }

    /// Sets the project's isolation mode. Switching does not touch running agents.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, [`AppError::Validation`] when
    /// [`IsolationMode::Worktrees`] is requested without a repo that has commits, or
    /// storage failures.
    pub async fn set_isolation(&self, id: ProjectId, mode: IsolationMode) -> AppResult<Project> {
        let mut project = self.get(id).await?;
        if mode == IsolationMode::Worktrees {
            let scan = self.deps.folder_scanner.scan(project.root()).await?;
            let has_committed = scan.repos.iter().any(|repo| repo.has_commits);
            if !has_committed {
                return Err(AppError::Validation(
                    "worktrees need a repository with commits. Create first commit".into(),
                ));
            }
        }
        project.set_isolation(mode);
        self.save_and_publish(project).await
    }

    /// Finds an existing project whose stored root equals `root` (already normalised by the scanner).
    async fn find_by_root(&self, root: &Path) -> AppResult<Option<Project>> {
        let projects = self.deps.projects.list().await?;
        Ok(projects.into_iter().find(|project| project.root() == root))
    }

    async fn save_and_publish(&self, project: Project) -> AppResult<Project> {
        self.deps.projects.save(&project).await?;
        self.deps.bus.publish(AppEvent::ProjectSaved {
            project: project.clone(),
        });
        Ok(project)
    }

    /// Creates the first commit in a project repo (user-initiated only).
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the project or repo is missing, validation
    /// from the workspace port, or storage failures while rescanning.
    pub async fn create_first_commit(&self, id: ProjectId, repo: RepoId) -> AppResult<Project> {
        let project = self.get(id).await?;
        let path = project
            .repos()
            .iter()
            .find(|candidate| candidate.id() == repo)
            .map(|candidate| candidate.path().to_path_buf())
            .ok_or_else(|| AppError::NotFound {
                entity: "repo",
                id: repo.to_string(),
            })?;
        self.deps.workspace.create_first_commit(&path).await?;
        self.rescan(id).await
    }

    fn build_repos(
        &self,
        project_id: ProjectId,
        scan: &FolderScan,
        keep: Option<&HashMap<PathBuf, RepoId>>,
    ) -> AppResult<Vec<Repo>> {
        let root_name = scan
            .root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("project");
        let mut used_names = HashSet::new();
        let mut repos = Vec::with_capacity(scan.repos.len());
        for detected in &scan.repos {
            let seed = if detected.path == scan.root {
                RepoNameSeed::Folder(root_name)
            } else {
                let folder = detected
                    .path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("repo");
                RepoNameSeed::Folder(folder)
            };
            let name = unique_repo_name(&seed, &mut used_names)?;
            let id = keep
                .and_then(|map| map.get(&detected.path).copied())
                .unwrap_or_else(|| RepoId::from_uuid(self.deps.ids.next_uuid()));
            let branch = detected
                .default_branch
                .clone()
                .unwrap_or_else(|| "main".into());
            let repo = Repo::new(
                id,
                project_id,
                name,
                detected.path.clone(),
                branch,
                detected.remote.clone(),
                Vec::new(),
            )?;
            repos.push(repo);
        }
        Ok(repos)
    }
}
