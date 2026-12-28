//! Builds the [`LaunchSpec`] for a live agent session.

use super::AgentService;
use crate::AppResult;
use crate::ports::LaunchSpec;
use kas_domain::Agent;
use std::path::{Path, PathBuf};

impl AgentService {
    pub(super) async fn attach_live_session(
        &self,
        agent: &mut Agent,
        cwd: PathBuf,
        resume_session: Option<kas_domain::SessionId>,
    ) -> AppResult<()> {
        let id = agent.id();
        // Whatever an earlier session asked, a new one does not wait for it.
        super::permissions::close_pending(&self.deps, &[id]).await?;
        let endpoint = self.deps.mcp.issue(
            id,
            agent.project_id(),
            super::lifecycle::toolset_for(agent.kind()),
        )?;
        let sink = self.make_sink(id);
        let mut spec = launch_spec(agent, &cwd, resume_session, endpoint);
        self.fill_protected_env_roots(&mut spec, agent).await?;
        self.deps.launch.prepare(&mut spec).await?;
        super::exec_env::add_exec_env(&mut spec, self.deps.kas_bin.as_deref());
        self.fill_extra_mcp(&mut spec, agent).await?;
        self.deliver_launch_skills(&spec, agent).await;
        self.redirect_temp(&mut spec, agent).await?;
        let session = self.deps.connector.start(spec, sink).await?;
        agent.set_session(session.session_id());
        agent.apply(kas_domain::AgentCommand::SessionReady)?;
        self.insert_session(id, session);
        Ok(())
    }
}

fn launch_spec(
    agent: &Agent,
    cwd: &Path,
    resume_session: Option<kas_domain::SessionId>,
    endpoint: crate::ports::McpEndpoint,
) -> LaunchSpec {
    LaunchSpec {
        agent_id: agent.id(),
        model: agent.model().clone(),
        permission_mode: agent.permission_mode(),
        cwd: cwd.to_path_buf(),
        resume_session,
        mcp: Some(endpoint),
        binary_override: None,
        extra_env: crate::ports::ProcessEnv::new(),
        extra_mcp: Vec::new(),
        extra_dirs: extra_dirs(agent, cwd),
        read_dirs: read_dirs(agent),
        protected_env_roots: Vec::new(),
    }
}

fn extra_dirs(agent: &Agent, cwd: &Path) -> Vec<PathBuf> {
    agent.workspace().map_or_default(|workspace| {
        workspace
            .checkouts()
            .into_iter()
            .filter(|checkout| checkout.path != cwd)
            .map(|checkout| checkout.path)
            .collect()
    })
}

fn read_dirs(agent: &Agent) -> Vec<PathBuf> {
    agent.workspace().map_or_default(|workspace| {
        workspace
            .read_only_checkouts()
            .iter()
            .map(|checkout| checkout.path.clone())
            .collect()
    })
}
