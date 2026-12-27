//! Storage scan passes every repo's default branch to the scanner.

use super::fx::fx;
use kas_app::{RepoDefaultBranch, ScanSnapshot, StorageDeps, StorageService};
use kas_domain::{Repo, RepoId, RepoName};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

struct BranchScanner {
    seen: Mutex<Vec<RepoDefaultBranch>>,
}

#[async_trait::async_trait]
impl kas_app::StorageScanner for BranchScanner {
    async fn scan(
        &self,
        _zone: &Path,
        _legacy: Option<&Path>,
        branches: &[RepoDefaultBranch],
    ) -> kas_app::AppResult<ScanSnapshot> {
        *self.seen.lock().unwrap() = branches.to_vec();
        Ok(ScanSnapshot {
            items: Vec::new(),
            volume_free_bytes: 1,
            volume_total_bytes: 1,
        })
    }

    async fn remove_under(&self, _zone: &Path, _target: &Path) -> kas_app::AppResult<u64> {
        Ok(0)
    }

    async fn is_build_output(&self, _worktree: &Path, _dir: &Path) -> bool {
        false
    }

    fn move_aside(&self, _from: &Path, _to: &Path) -> kas_app::AppResult<()> {
        Ok(())
    }

    async fn ensure_dir(&self, path: &Path) -> kas_app::AppResult<()> {
        if path.as_os_str().is_empty() {
            return Err(kas_app::AppError::Validation("empty path".into()));
        }
        Ok(())
    }

    fn different_volume(&self, left: &Path, right: &Path) -> bool {
        left.as_os_str().is_empty() && right.as_os_str().is_empty()
    }

    async fn volume_space(&self, path: &Path) -> (u64, u64) {
        let marker = u64::from(!path.as_os_str().is_empty());
        (marker, marker)
    }
}

#[tokio::test]
async fn scan_uses_each_repo_default_branch() {
    let fx = fx().await;
    let mut stored = fx
        .deps
        .projects
        .get(fx.project.id())
        .await
        .unwrap()
        .unwrap();
    let flagged = RepoId::from_uuid(Uuid::from_u128(88));
    let extra_path = PathBuf::from(stored.root()).join("scan-root");
    let extra = Repo::new(
        flagged,
        stored.id(),
        RepoName::new("scan-root").unwrap(),
        extra_path.clone(),
        "develop".to_owned(),
        None,
        Vec::new(),
    )
    .unwrap();
    let mut repos = Vec::from(stored.repos());
    repos.push(extra);
    stored.set_repos(repos).expect("repos");
    stored.set_primary_repo(flagged).unwrap();
    fx.deps.projects.save(&stored).await.expect("save");
    let scanner = Arc::new(BranchScanner {
        seen: Mutex::new(Vec::new()),
    });
    let data_dir = fx.project.root().join("data-primary");
    let storage = StorageService::new(StorageDeps {
        data_dir,
        governor: Arc::clone(&fx.governor),
        projects: Arc::clone(&fx.deps.projects),
        agents: Arc::clone(&fx.deps.agents),
        bus: Arc::clone(&fx.bus) as Arc<dyn kas_app::EventBus>,
        clock: Arc::clone(&fx.clock) as Arc<dyn kas_app::Clock>,
        marks: Arc::clone(&fx.marks) as Arc<dyn kas_app::StorageMarks>,
        scanner: Arc::clone(&scanner) as Arc<dyn kas_app::StorageScanner>,
        workspace: Arc::clone(&fx.workspace) as Arc<dyn kas_app::Workspace>,
        deliverer: Arc::clone(&fx.deliverer) as Arc<dyn kas_app::MessageDeliverer>,
    });
    storage.scan_now(fx.project.id()).await.unwrap();
    let seen = scanner.seen.lock().unwrap().clone();
    assert!(
        seen.iter()
            .any(|item| item.repo_path == extra_path && item.default_branch == "develop"),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|item| item.default_branch == "main"),
        "{seen:?}"
    );
}
