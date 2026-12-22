//! Axum WebSocket upgrade and authenticated connection loop for `/ui`.

use crate::DaemonIdentity;
use crate::MemoryService;
use crate::ShutdownHandle;
use crate::auth;
use crate::doctor::DoctorRunner;
use crate::handle::Handler;
use crate::mapping;
use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::get;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use kas_app::{
    AgentService, AutonomyService, ChangesetService, CheckpointService, CommandService,
    ContextService, CoordinatorService, DataService, Deps, LimitService, MailboxService,
    MergeQueueService, ModelCatalogService, OnboardingService, OverlapService, PanicService,
    PlanService, ProviderSetupService, QuestionService, ReportService, ResourceGovernor,
    ReviewService, ReviewerService, RulesService, SecretsService, SettingsService, StatsService,
    StorageService, TimelineService, ToolingService, UsageService,
};
use kas_protocol::{ApiError, ClientMessage, ErrorCode, PROTOCOL_VERSION, ServerMessage};
use std::sync::Arc;
use tokio::sync::mpsc;

/// Shared state for the UI WebSocket route.
#[derive(Clone)]
pub(crate) struct UiState {
    pub(crate) deps: Deps,
    pub(crate) agents: Arc<AgentService>,
    pub(crate) mailbox: Arc<MailboxService>,
    pub(crate) commands: Arc<CommandService>,
    pub(crate) panic: Arc<PanicService>,
    pub(crate) review: Arc<ReviewService>,
    pub(crate) checkpoints: Arc<CheckpointService>,
    pub(crate) timeline: Arc<TimelineService>,
    pub(crate) data: Arc<DataService>,
    pub(crate) limits: Arc<LimitService>,
    pub(crate) coordinator: Arc<CoordinatorService>,
    pub(crate) settings: Arc<SettingsService>,
    pub(crate) setup: Arc<ProviderSetupService>,
    pub(crate) model_catalog: Arc<ModelCatalogService>,
    pub(crate) memory: Arc<MemoryService>,
    pub(crate) plan: Arc<PlanService>,
    pub(crate) rules: Arc<RulesService>,
    pub(crate) context: Arc<ContextService>,
    pub(crate) governor: Arc<ResourceGovernor>,
    pub(crate) storage: Arc<StorageService>,
    pub(crate) overlap: Arc<OverlapService>,
    pub(crate) merge_queue: Arc<MergeQueueService>,
    pub(crate) reports: Arc<ReportService>,
    pub(crate) autonomy: Arc<AutonomyService>,
    pub(crate) secrets: Arc<SecretsService>,
    pub(crate) questions: Arc<QuestionService>,
    pub(crate) changesets: Arc<ChangesetService>,
    pub(crate) onboarding: Arc<OnboardingService>,
    pub(crate) tooling: Arc<ToolingService>,
    pub(crate) usage: Arc<UsageService>,
    pub(crate) stats: Arc<StatsService>,
    pub(crate) reviewer: Arc<ReviewerService>,
    pub(crate) set_semantic_search: crate::SetSemanticSearch,
    pub(crate) get_semantic_search: crate::GetSemanticSearch,
    pub(crate) doctor: DoctorRunner,
    pub(crate) identity: DaemonIdentity,
    pub(crate) shutdown: ShutdownHandle,
    pub(crate) token: Arc<str>,
}

/// Builds the axum router exposing `GET /ui` as a WebSocket upgrade.
pub(crate) fn router(state: UiState) -> Router {
    Router::new()
        .route("/ui", get(upgrade_ui))
        .with_state(state)
}

async fn upgrade_ui(ws: WebSocketUpgrade, State(state): State<UiState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_connection(socket, state))
}

async fn handle_connection(socket: WebSocket, state: UiState) {
    let (mut sender, mut receiver) = socket.split();
    if !authenticate(
        &mut sender,
        &mut receiver,
        state.token.as_ref(),
        &state.identity,
    )
    .await
    {
        return;
    }
    let handler = Arc::new(Handler::new(
        state.deps.clone(),
        Arc::clone(&state.agents),
        Arc::clone(&state.mailbox),
        Arc::clone(&state.coordinator),
        Arc::clone(&state.settings),
        crate::UiHost {
            commands: Arc::clone(&state.commands),
            panic: Arc::clone(&state.panic),
            review: Arc::clone(&state.review),
            checkpoints: Arc::clone(&state.checkpoints),
            timeline: Arc::clone(&state.timeline),
            data: Arc::clone(&state.data),
            limits: Arc::clone(&state.limits),
            setup: Arc::clone(&state.setup),
            model_catalog: Arc::clone(&state.model_catalog),
            memory: Arc::clone(&state.memory),
            plan: Arc::clone(&state.plan),
            rules: Arc::clone(&state.rules),
            context: Arc::clone(&state.context),
            governor: Arc::clone(&state.governor),
            storage: Arc::clone(&state.storage),
            overlap: Arc::clone(&state.overlap),
            merge_queue: Arc::clone(&state.merge_queue),
            reports: Arc::clone(&state.reports),
            autonomy: Arc::clone(&state.autonomy),
            secrets: Arc::clone(&state.secrets),
            questions: Arc::clone(&state.questions),
            changesets: Arc::clone(&state.changesets),
            onboarding: Arc::clone(&state.onboarding),
            tooling: Arc::clone(&state.tooling),
            usage: Arc::clone(&state.usage),
            stats: Arc::clone(&state.stats),
            reviewer: Arc::clone(&state.reviewer),
            set_semantic_search: Arc::clone(&state.set_semantic_search),
            get_semantic_search: Arc::clone(&state.get_semantic_search),
            doctor: Arc::clone(&state.doctor),
            identity: state.identity.clone(),
            shutdown: state.shutdown.clone(),
        },
    ));
    let mut events = Some(state.deps.bus.subscribe());
    serve_authenticated(&mut sender, &mut receiver, handler, &mut events).await;
}

async fn authenticate(
    sender: &mut SplitSink<WebSocket, Message>,
    receiver: &mut SplitStream<WebSocket>,
    expected_token: &str,
    identity: &DaemonIdentity,
) -> bool {
    let Some(first) = receiver.next().await else {
        return false;
    };
    let Ok(Message::Text(text)) = first else {
        let _ = reject(sender, ErrorCode::BadRequest, "expected a text hello frame").await;
        return false;
    };
    let parsed = serde_json::from_str::<ClientMessage>(&text);
    let (protocol_version, token) = match parsed {
        Ok(ClientMessage::Hello {
            protocol_version,
            token,
            client: _,
        }) => (protocol_version, token),
        Ok(_) => {
            let _ = reject(sender, ErrorCode::BadRequest, "first frame must be hello").await;
            return false;
        }
        Err(err) => {
            let _ = reject(
                sender,
                ErrorCode::BadRequest,
                &format!("invalid hello json: {err}"),
            )
            .await;
            return false;
        }
    };
    if protocol_version != PROTOCOL_VERSION {
        let message = format!("client protocol {protocol_version}, server {PROTOCOL_VERSION}");
        let _ = reject(sender, ErrorCode::VersionMismatch, &message).await;
        return false;
    }
    if !auth::token_matches(expected_token, &token) {
        let _ = reject(sender, ErrorCode::Unauthorized, "invalid ui token").await;
        return false;
    }
    send_json(
        sender,
        &ServerMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
            daemon_version: identity.version.clone(),
            build_id: Some(identity.build_id.clone()),
        },
    )
    .await
    .is_ok()
}

async fn serve_authenticated(
    sender: &mut SplitSink<WebSocket, Message>,
    receiver: &mut SplitStream<WebSocket>,
    handler: Arc<Handler>,
    events: &mut Option<Box<dyn kas_app::EventStream>>,
) {
    // Serialize all outbound frames on this task, but run request handlers concurrently so one
    // slow provider call (for example set_permission_mode) never stalls list_agents / tail.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<ServerMessage>();
    loop {
        tokio::select! {
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        dispatch_text(Arc::clone(&handler), out_tx.clone(), &text);
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                }
            }
            outgoing = out_rx.recv() => {
                let Some(message) = outgoing else {
                    break;
                };
                if send_json(sender, &message).await.is_err() {
                    break;
                }
            }
            event = next_bus_event(events) => {
                match event {
                    Some(app_event) => {
                        let Some(event) = mapping::event(app_event) else {
                            continue;
                        };
                        let message = ServerMessage::Event { event };
                        if out_tx.send(message).is_err() {
                            break;
                        }
                    }
                    None => {
                        // Bus closed or non-waiting fake: stop polling events.
                        *events = None;
                    }
                }
            }
        }
    }
}

async fn next_bus_event(
    events: &mut Option<Box<dyn kas_app::EventStream>>,
) -> Option<kas_app::AppEvent> {
    match events.as_mut() {
        Some(stream) => stream.next().await,
        None => std::future::pending().await,
    }
}

fn dispatch_text(handler: Arc<Handler>, out_tx: mpsc::UnboundedSender<ServerMessage>, text: &str) {
    let Ok(message) = serde_json::from_str::<ClientMessage>(text) else {
        return;
    };
    match message {
        ClientMessage::Hello { .. } => {}
        ClientMessage::Request { id, command } => {
            tokio::spawn(async move {
                let outcome = handler.handle(command).await;
                let _ = out_tx.send(ServerMessage::Response { id, outcome });
            });
        }
    }
}

async fn reject(
    sender: &mut SplitSink<WebSocket, Message>,
    code: ErrorCode,
    message: &str,
) -> Result<(), ()> {
    send_json(
        sender,
        &ServerMessage::Rejected {
            error: ApiError {
                code,
                message: message.to_owned(),
            },
        },
    )
    .await
}

async fn send_json(
    sender: &mut SplitSink<WebSocket, Message>,
    message: &ServerMessage,
) -> Result<(), ()> {
    let payload = serde_json::to_string(message).map_err(|_| ())?;
    sender
        .send(Message::Text(payload.into()))
        .await
        .map_err(|_| ())
}
