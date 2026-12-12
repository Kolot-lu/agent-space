//! Generic ACP connector: spawns a provider profile binary and speaks ACP over stdio.

mod map;
#[cfg(test)]
mod replay;
mod session;
pub(crate) mod stdio;

use crate::error::{ProviderError, ProviderResult, into_app_result};
use crate::profiles::{
    check_claude, check_cursor, claude_mode_config_value, claude_model_config_value,
    cursor_mode_config_value, cursor_model_config_value,
};
use crate::registry::ProviderRegistry;
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    HttpHeader, InitializeRequest, McpServer, McpServerHttp, NewSessionRequest, PermissionOptionId,
    RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    SelectedPermissionOutcome, SessionNotification, SetSessionConfigOptionRequest,
};
use agent_client_protocol::{Agent, Client};
use as_app::{
    AgentConnector, AgentSession, AppError, AppResult, EventSink, LaunchSpec, ProviderHealth,
};
use as_domain::{ModelChoice, PermissionMode, PermissionRequestId, ProviderId, SessionId};
use session::{AcpSession, SessionCommand, session_command_loop};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio as StdStdio;
use std::sync::Arc;
use tokio::process::Command;
use tokio::sync::{Mutex, mpsc, oneshot};

/// ACP-backed [`AgentConnector`].
///
/// Construct with [`AcpConnector::new`] or the test helper [`AcpConnector::fake`].
pub struct AcpConnector {
    registry: ProviderRegistry,
}

impl AcpConnector {
    /// Creates a connector that resolves providers through `registry`.
    #[must_use]
    pub fn new(registry: ProviderRegistry) -> Self {
        Self { registry }
    }

    /// Test helper: registry with only `fake`, launching `binary`.
    ///
    /// # Errors
    /// Returns [`AppError::Provider`] when the fake profile cannot be built.
    pub fn fake(binary: impl Into<PathBuf>) -> AppResult<Self> {
        let registry = ProviderRegistry::with_fake(binary.into()).map_err(AppError::from)?;
        Ok(Self::new(registry))
    }

    /// Sets `FAKE_ACP_SCRIPT` on the registered fake profile (for tests).
    ///
    /// # Errors
    /// Returns [`AppError::Provider`] when `fake` is not registered.
    pub fn with_fake_script(mut self, script: impl Into<PathBuf>) -> AppResult<Self> {
        let provider = ProviderId::new("fake").map_err(AppError::from)?;
        let profile = self.registry.get_mut(&provider).map_err(AppError::from)?;
        *profile = profile.clone().with_script(script.into());
        Ok(self)
    }
}

#[async_trait::async_trait]
impl AgentConnector for AcpConnector {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        into_app_result(self.start_inner(spec, sink).await)
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        match self.registry.get(provider) {
            Ok(profile) if profile.provider().as_str() == "fake" => ProviderHealth {
                provider: provider.clone(),
                installed: true,
                version: Some("fake".to_owned()),
                logged_in: Some(true),
                problems: Vec::new(),
                fix_hint: None,
            },
            Ok(profile) if profile.provider().as_str() == "claude" => {
                check_claude(provider, profile.binary()).await
            }
            Ok(profile) if profile.provider().as_str() == "cursor" => {
                check_cursor(provider, profile.binary()).await
            }
            Ok(_) => ProviderHealth {
                provider: provider.clone(),
                installed: true,
                version: None,
                logged_in: None,
                problems: Vec::new(),
                fix_hint: None,
            },
            Err(_) => ProviderHealth {
                provider: provider.clone(),
                installed: false,
                version: None,
                logged_in: None,
                problems: vec![format!("provider `{provider}` is not registered")],
                fix_hint: Some("register the provider profile or use `fake` in tests".to_owned()),
            },
        }
    }
}

impl AcpConnector {
    async fn start_inner(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> ProviderResult<Arc<dyn AgentSession>> {
        if spec.resume_session.is_some() {
            return Err(ProviderError::provider(
                "session resume (session/load) is not implemented yet; planned with provider profiles",
            ));
        }
        let profile = self.registry.get(&spec.model.provider)?.clone();
        let provider_name = profile.provider().as_str().to_owned();
        // Shared ProcessRunner will own spawning later; temporary direct tokio::process here.
        let mut command = Command::new(profile.binary());
        command
            .args(profile.args())
            .envs(profile.env().iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .current_dir(&spec.cwd)
            .stdin(StdStdio::piped())
            .stdout(StdStdio::piped())
            .stderr(StdStdio::piped())
            .kill_on_drop(true);
        let mut child = command
            .spawn()
            .map_err(|err| ProviderError::runtime(format!("spawn provider process: {err}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ProviderError::runtime("provider stdin pipe missing"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ProviderError::runtime("provider stdout pipe missing"))?;
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(async move {
                use tokio::io::{AsyncBufReadExt, BufReader};
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(_line)) = lines.next_line().await {}
            });
        }
        let transport = stdio::child_byte_streams(stdin, stdout);
        let (ready_tx, ready_rx) = oneshot::channel::<ProviderResult<SessionId>>();
        let (cmd_tx, cmd_rx) = mpsc::channel::<SessionCommand>(32);
        let pending = Arc::new(Mutex::new(HashMap::<
            PermissionRequestId,
            oneshot::Sender<String>,
        >::new()));
        let pending_for_handlers = Arc::clone(&pending);
        let sink_for_handlers = Arc::clone(&sink);
        let cwd = spec.cwd.clone();
        let mcp = spec.mcp.clone();
        let model = spec.model.clone();
        let permission_mode = spec.permission_mode;
        let child = Arc::new(Mutex::new(Some(child)));
        let child_for_task = Arc::clone(&child);
        tokio::spawn(async move {
            let run = run_connection(
                transport,
                cwd,
                mcp,
                provider_name,
                model,
                permission_mode,
                sink_for_handlers,
                pending_for_handlers,
                cmd_rx,
                ready_tx,
            )
            .await;
            if let Err(_err) = run {
                let mut guard = child_for_task.lock().await;
                if let Some(mut child) = guard.take() {
                    let _ = child.kill().await;
                }
            }
        });
        let session_id = ready_rx
            .await
            .map_err(|_| ProviderError::provider("ACP connection task ended before ready"))??;
        Ok(Arc::new(AcpSession {
            session_id,
            cmd_tx,
            pending,
            child,
        }))
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_connection(
    transport: impl agent_client_protocol::ConnectTo<Client> + 'static,
    cwd: PathBuf,
    mcp: Option<as_app::McpEndpoint>,
    provider_name: String,
    model: ModelChoice,
    permission_mode: PermissionMode,
    sink: Arc<dyn EventSink>,
    pending: Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    mut cmd_rx: mpsc::Receiver<SessionCommand>,
    ready_tx: oneshot::Sender<ProviderResult<SessionId>>,
) -> ProviderResult<()> {
    let sink_n = Arc::clone(&sink);
    let sink_p = Arc::clone(&sink);
    let pending_p = Arc::clone(&pending);
    let outcome = Client
        .v1()
        .name("agent-space")
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                for kind in map::map_session_update(notification.update) {
                    sink_n.emit(kind).await;
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                let prompt = map::map_permission_prompt(&request);
                let request_id = sink_p.request_permission(prompt).await;
                let (tx, rx) = oneshot::channel();
                pending_p.lock().await.insert(request_id, tx);
                let response = match rx.await {
                    Ok(option_id) => {
                        RequestPermissionResponse::new(RequestPermissionOutcome::Selected(
                            SelectedPermissionOutcome::new(PermissionOptionId::new(option_id)),
                        ))
                    }
                    Err(_) => RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled),
                };
                responder.respond(response)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(
            transport,
            |cx: agent_client_protocol::v1::ConnectionTo<Agent>| async move {
                let _init = cx
                    .send_request(InitializeRequest::new(ProtocolVersion::V1))
                    .block_task()
                    .await?;
                let mut new_session = NewSessionRequest::new(cwd);
                if let Some(endpoint) = mcp {
                    let server =
                        McpServer::Http(McpServerHttp::new("agent-space", endpoint.url).headers(
                            vec![HttpHeader::new(
                                "Authorization",
                                format!("Bearer {}", endpoint.bearer_token),
                            )],
                        ));
                    new_session = new_session.mcp_servers(vec![server]);
                }
                let created = cx.send_request(new_session).block_task().await?;
                let session_id = match SessionId::new(created.session_id.0.to_string()) {
                    Ok(id) => id,
                    Err(err) => {
                        let _ = ready_tx.send(Err(ProviderError::provider(format!(
                            "invalid ACP session id: {err}"
                        ))));
                        return Err(agent_client_protocol::Error::new(
                            agent_client_protocol::ErrorCode::INTERNAL_ERROR,
                            format!("invalid ACP session id: {err}"),
                        ));
                    }
                };
                let acp_session_id = created.session_id.clone();
                apply_provider_session_config(
                    &cx,
                    &provider_name,
                    &acp_session_id,
                    &model,
                    permission_mode,
                )
                .await?;
                if ready_tx.send(Ok(session_id)).is_err() {
                    return Ok(());
                }
                session_command_loop(cx, acp_session_id, sink, pending, &mut cmd_rx).await?;
                Ok(())
            },
        )
        .await;
    outcome.map_err(ProviderError::from)
}

async fn apply_provider_session_config(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    provider_name: &str,
    session_id: &agent_client_protocol::v1::schema::SessionId,
    model: &ModelChoice,
    permission_mode: PermissionMode,
) -> Result<(), agent_client_protocol::Error> {
    let (model_config, permission_config) = match provider_name {
        "claude" => (
            claude_model_config_value(&model.model),
            claude_mode_config_value(permission_mode),
        ),
        "cursor" => (
            cursor_model_config_value(&model.model),
            cursor_mode_config_value(permission_mode),
        ),
        _ => return Ok(()),
    };
    cx.send_request(SetSessionConfigOptionRequest::new(
        session_id.clone(),
        "model",
        model_config.as_str(),
    ))
    .block_task()
    .await?;
    cx.send_request(SetSessionConfigOptionRequest::new(
        session_id.clone(),
        "mode",
        permission_config,
    ))
    .block_task()
    .await?;
    Ok(())
}
