//! Rejecting connector/workspace doubles for tests that never launch agents.

use crate::ports::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, ProviderHealth, Workspace,
};
use crate::{AppError, AppResult};
use kas_domain::{AgentName, ProjectId, ProviderId};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Connector that always fails `start` and reports not installed.
#[derive(Debug, Default)]
pub struct RejectingConnector;

#[async_trait::async_trait]
impl AgentConnector for RejectingConnector {
    async fn start(
        &self,
        _spec: LaunchSpec,
        _sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        Err(AppError::Provider("stub".into()))
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        ProviderHealth {
            provider: provider.clone(),
            installed: false,
            version: None,
            logged_in: None,
            problems: Vec::new(),
            fix_hint: None,
        }
    }
}

/// Workspace that always fails worktree creation.
#[derive(Debug, Default)]
pub struct RejectingWorkspace;

#[async_trait::async_trait]
impl Workspace for RejectingWorkspace {
    async fn create_worktree(
        &self,
        _project: ProjectId,
        _agent: &AgentName,
        _repo: &Path,
    ) -> AppResult<PathBuf> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn remove_worktree(&self, _worktree: &Path) -> AppResult<()> {
        Ok(())
    }
}
