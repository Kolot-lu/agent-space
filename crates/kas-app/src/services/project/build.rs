//! Build domain repos from a folder scan, keeping ids, roles and primary on rescan.

use super::ProjectService;
use super::naming::{RepoNameSeed, unique_repo_name};
use crate::AppResult;
use crate::ports::FolderScan;
use kas_domain::{ProjectId, Repo, RepoAccess, RepoId, RoleName, plain_path};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Stored fields kept when a rescanned path matches.
pub(super) struct KeptRepo {
    pub id: RepoId,
    pub roles: Vec<RoleName>,
    pub readers: Vec<RoleName>,
    pub denied: Vec<RoleName>,
    pub primary: bool,
}

impl ProjectService {
    pub(super) fn build_repos(
        &self,
        project_id: ProjectId,
        scan: &FolderScan,
        keep: Option<&HashMap<PathBuf, KeptRepo>>,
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
            let kept = keep.and_then(|map| map.get(&plain_path(&detected.path)));
            let id = kept.map_or_else(
                || RepoId::from_uuid(self.deps.ids.next_uuid()),
                |item| item.id,
            );
            let branch = detected
                .default_branch
                .clone()
                .unwrap_or_else(|| "main".into());
            let mut repo = Repo::new(
                id,
                project_id,
                name,
                detected.path.clone(),
                branch,
                detected.remote.clone(),
                kept.map_or_else(Vec::new, |item| item.roles.clone()),
            )?;
            if let Some(item) = kept {
                for role in &item.readers {
                    repo.set_access(role, RepoAccess::Read);
                }
                for role in &item.denied {
                    repo.set_access(role, RepoAccess::None);
                }
            }
            if kept.is_some_and(|item| item.primary) {
                repo.set_primary(true);
            }
            repos.push(repo);
        }
        flag_primary(&mut repos, scan, keep.is_none());
        Ok(repos)
    }
}

fn flag_primary(repos: &mut [Repo], scan: &FolderScan, created: bool) {
    if created {
        for repo in repos.iter_mut() {
            repo.set_primary(false);
        }
        let index = root_index(repos, scan).or_else(|| (!repos.is_empty()).then_some(0));
        if let Some(index) = index {
            repos[index].set_primary(true);
        }
        return;
    }
    if repos.iter().any(Repo::is_primary) {
        return;
    }
    if let Some(first) = repos.first_mut() {
        first.set_primary(true);
    }
}

fn root_index(repos: &[Repo], scan: &FolderScan) -> Option<usize> {
    if !scan.root_is_repo {
        return None;
    }
    let root = plain_path(&scan.root);
    repos
        .iter()
        .position(|repo| plain_path(repo.path()) == root)
}
