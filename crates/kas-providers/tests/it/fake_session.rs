//! End-to-end tests of [`AcpConnector`] against `fake-acp-agent`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) use kas_app::{
    AgentConnector, AgentSession, AppResult, EventSink, LaunchSpec, PermissionPrompt, PromptInput,
};
pub(crate) use kas_domain::{
    AccountUsage, AgentEventKind, AgentId, ModelChoice, ModelId, PermissionMode,
    PermissionRequestId, ProviderId, SessionId, StopReason, UsageMeterKind,
};
pub(crate) use std::collections::VecDeque;
pub(crate) use std::path::PathBuf;
pub(crate) use std::sync::Arc;
pub(crate) use std::time::Duration;
pub(crate) use tokio::sync::Mutex;
pub(crate) use uuid::Uuid;

pub(crate) struct RecordingSink {
    events: Mutex<Vec<AgentEventKind>>,
    permissions: Mutex<VecDeque<(PermissionRequestId, PermissionPrompt)>>,
    usages: Mutex<Vec<AccountUsage>>,
}

impl RecordingSink {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::empty())
    }

    pub(crate) fn empty() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            permissions: Mutex::new(VecDeque::new()),
            usages: Mutex::new(Vec::new()),
        }
    }

    pub(crate) async fn usages(&self) -> Vec<AccountUsage> {
        self.usages.lock().await.clone()
    }

    pub(crate) async fn wait_for_usage(&self, timeout: Duration) -> Vec<AccountUsage> {
        wait_until(timeout, || async {
            let snapshot = self.usages().await;
            (!snapshot.is_empty()).then_some(snapshot)
        })
        .await
        .unwrap_or_else(Vec::new)
    }

    pub(crate) async fn events(&self) -> Vec<AgentEventKind> {
        self.events.lock().await.clone()
    }

    pub(crate) async fn wait_for(
        &self,
        predicate: impl Fn(&[AgentEventKind]) -> bool,
        timeout: Duration,
    ) -> Vec<AgentEventKind> {
        if let Some(snapshot) = wait_until(timeout, || async {
            let snapshot = self.events().await;
            predicate(&snapshot).then_some(snapshot)
        })
        .await
        {
            return snapshot;
        }
        self.events().await
    }

    async fn pop_permission(&self) -> Option<(PermissionRequestId, PermissionPrompt)> {
        wait_until(Duration::from_secs(5), || async {
            self.permissions.lock().await.pop_front()
        })
        .await
    }
}

async fn wait_until<T, F, Fut>(timeout: Duration, mut poll: F) -> Option<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<T>>,
{
    let start = tokio::time::Instant::now();
    loop {
        if let Some(value) = poll().await {
            return Some(value);
        }
        if start.elapsed() > timeout {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[async_trait::async_trait]
impl EventSink for RecordingSink {
    async fn emit(&self, kind: AgentEventKind) {
        self.events.lock().await.push(kind);
    }

    async fn request_permission(
        &self,
        id: PermissionRequestId,
        prompt: PermissionPrompt,
    ) -> AppResult<()> {
        self.permissions.lock().await.push_back((id, prompt));
        Ok(())
    }

    async fn account_usage(&self, usage: AccountUsage) {
        self.usages.lock().await.push(usage);
    }
}

pub(crate) fn fake_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fake-acp-agent"))
}

pub(crate) fn script_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/scripts")
        .join(name)
}

pub(crate) fn launch_spec() -> LaunchSpec {
    LaunchSpec::new(
        AgentId::from_uuid(Uuid::nil()),
        ModelChoice {
            provider: ProviderId::new("fake").expect("fake id"),
            model: ModelId::new("fake-model").expect("model id"),
            reasoning_effort: None,
        },
        PermissionMode::Manual,
        std::env::temp_dir(),
    )
}

pub(crate) async fn start_session(
    script: &str,
) -> (
    Arc<dyn AgentSession>,
    Arc<RecordingSink>,
    Arc<dyn AgentConnector>,
) {
    let connector = crate::common::fake_connector()
        .with_fake_script(script_path(script))
        .expect("script");
    let (session, sink) = start_on(&connector, launch_spec()).await;
    (session, sink, Arc::new(connector))
}

/// Starts `spec` on `connector` with a fresh recording sink.
pub(crate) async fn start_on(
    connector: &dyn AgentConnector,
    spec: LaunchSpec,
) -> (Arc<dyn AgentSession>, Arc<RecordingSink>) {
    let sink = RecordingSink::new();
    let session = connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    (session, sink)
}

/// Starts a fake ACP session with a config-option log file (for permission-mode tests).
pub(crate) async fn start_logged_fake(
    provider: &str,
    model: &str,
    script: &str,
) -> (
    Arc<dyn AgentSession>,
    Arc<RecordingSink>,
    tempfile::NamedTempFile,
) {
    let (connector, config_log) = logged_fake_connector(provider, script, &[]);
    let sink = RecordingSink::new();
    let session = connector
        .start(
            logged_spec(provider, model),
            Arc::clone(&sink) as Arc<dyn EventSink>,
        )
        .await
        .expect("start session");
    (session, sink, config_log)
}

/// Launch spec for the provider/model pair used by [`logged_fake_connector`].
pub(crate) fn logged_spec(provider: &str, model: &str) -> LaunchSpec {
    let mut spec = launch_spec();
    spec.model.provider = ProviderId::new(provider).expect("provider id");
    spec.model.model = ModelId::new(model).expect("model");
    spec.permission_mode = PermissionMode::Manual;
    spec
}

/// Connector over a fake-agent profile carrying `provider`'s model/mode mapping, logging every
/// `session/set_config_option` to the returned file. `extra_env` is added to the agent's env.
pub(crate) fn logged_fake_connector(
    provider: &str,
    script: &str,
    extra_env: &[(&str, String)],
) -> (kas_providers::AcpConnector, tempfile::NamedTempFile) {
    let config_log = tempfile::NamedTempFile::new().expect("config log");
    let mut env = std::collections::BTreeMap::new();
    env.insert(
        "FAKE_ACP_SCRIPT".to_owned(),
        script_path(script).display().to_string(),
    );
    env.insert(
        "FAKE_ACP_CONFIG_LOG".to_owned(),
        config_log.path().display().to_string(),
    );
    for (key, value) in extra_env {
        env.insert((*key).to_owned(), value.clone());
    }
    let mut profile = kas_providers::ProviderProfile::new(
        ProviderId::new(provider).expect("provider id"),
        fake_bin(),
        Vec::new(),
        env,
    )
    .with_supports_load(true);
    let announces = builtin_session_config(provider)
        .is_some_and(|template| template.capabilities().announces_mcp_calls());
    profile = profile.clone().with_capabilities(
        (*profile.capabilities())
            .with_extra_dirs(true)
            .with_announced_mcp_calls(announces),
    );
    // Carry ACP mode/model mapping data from the real provider profile (not a name match in acp/).
    if let Some(template) = builtin_session_config(provider) {
        if let Some(mode) = template.mode_config() {
            profile = profile.with_mode_config(mode);
        }
        if let Some(model_style) = template.model_config() {
            profile = profile.with_model_config(model_style);
        }
        if let Some(effort) = template.effort_config() {
            profile = profile.with_effort_config(effort);
        }
    }
    let mut registry = kas_providers::ProviderRegistry::new();
    registry.insert(profile);
    (crate::common::connector(registry), config_log)
}

fn builtin_session_config(provider: &str) -> Option<kas_providers::ProviderProfile> {
    match provider {
        "claude" => kas_providers::ProviderProfile::claude().ok(),
        "cursor" => kas_providers::ProviderProfile::cursor().ok(),
        "opencode" => kas_providers::ProviderProfile::opencode().ok(),
        _ => None,
    }
}

pub(crate) fn has_assistant_text(events: &[AgentEventKind], expected: &str) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            AgentEventKind::AssistantText { text } if text == expected
        )
    })
}

pub(crate) fn has_turn_finished(events: &[AgentEventKind], reason: StopReason) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            AgentEventKind::TurnFinished { stop_reason } if *stop_reason == reason
        )
    })
}

pub(crate) async fn wait_for_text_and_end_turn(
    sink: &RecordingSink,
    text: &str,
) -> Vec<AgentEventKind> {
    let expected = text.to_owned();
    sink.wait_for(
        move |events| {
            has_assistant_text(events, &expected) && has_turn_finished(events, StopReason::EndTurn)
        },
        Duration::from_secs(5),
    )
    .await
}

#[path = "fake_session/attachments.rs"]
mod attachments;
#[path = "fake_session/compaction.rs"]
mod compaction;
#[path = "fake_session/effort.rs"]
mod effort;
#[path = "fake_session/env_guard.rs"]
mod env_guard;
#[path = "fake_session/follow_up.rs"]
mod follow_up;
#[path = "fake_session/instant_answer.rs"]
mod instant_answer;
#[path = "fake_session/mcp.rs"]
mod mcp;
#[path = "fake_session/mode.rs"]
mod mode;
#[path = "fake_session/mode_hang.rs"]
mod mode_hang;
#[path = "fake_session/own_tools.rs"]
mod own_tools;
#[path = "fake_session/quota.rs"]
mod quota;
#[path = "fake_session/refused.rs"]
mod refused;
#[path = "fake_session/steer.rs"]
mod steer;
#[path = "fake_session/turns.rs"]
mod turns;
#[path = "fake_session/usage.rs"]
mod usage;
