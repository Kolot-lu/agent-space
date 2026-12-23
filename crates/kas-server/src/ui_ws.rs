//! Axum WebSocket upgrade and authenticated connection loop for `/ui`.

mod auth_device;
mod auth_token;
mod authenticate;
mod forward;
mod frames;

use crate::DaemonIdentity;
use crate::MemoryService;
use crate::ShutdownHandle;
use crate::doctor::DoctorRunner;
use crate::forward::ForwardAdmission;
use crate::handle::{Handler, Session};
use crate::mapping;
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::Extensions;
use axum::response::IntoResponse;
use axum::routing::get;
use frames::{Sender, send_json};
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use kas_app::{
    AgentService, AutonomyService, ChangesetService, CheckpointService, CommandService,
    ContextService, CoordinatorService, DataService, Deps, ForgeService, LimitService,
    MailboxService, MergeQueueService, ModelCatalogService, NotifyService, OnboardingService,
    OverlapService, PanicService, PlanService, PreviewService, ProviderSetupService,
    QuestionService, RemoteAccessService, ReportService, ResourceGovernor, ReviewService,
    ReviewerService, RulesService, SecretsService, SettingsService, StatsService, StorageService,
    TemplateService, TimelineService, ToolingService, TransferService, UpdateService, UsageService,
};
use kas_protocol::{ClientMessage, ServerMessage};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};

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
    pub(crate) preview: Arc<PreviewService>,
    pub(crate) notify: Arc<NotifyService>,
    pub(crate) templates: Arc<TemplateService>,
    pub(crate) merge_queue: Arc<MergeQueueService>,
    pub(crate) forge: Arc<ForgeService>,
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
    pub(crate) transfer: Arc<TransferService>,
    pub(crate) remote: Arc<RemoteAccessService>,
    pub(crate) update: Arc<UpdateService>,
    pub(crate) forward: Arc<ForwardAdmission>,
    pub(crate) folders: Arc<crate::DeviceFolders>,
    pub(crate) set_semantic_search: crate::SetSemanticSearch,
    pub(crate) get_semantic_search: crate::GetSemanticSearch,
    pub(crate) doctor: DoctorRunner,
    pub(crate) identity: DaemonIdentity,
    pub(crate) shutdown: ShutdownHandle,
    pub(crate) archive_jobs: Arc<crate::handle::ArchiveJobs>,
    pub(crate) token: Arc<str>,
}

/// Builds the axum router: `GET /ui` and `GET /forward/<port>`, both WebSocket upgrades.
pub(crate) fn router(state: UiState) -> Router {
    Router::new()
        .route("/ui", get(upgrade_ui))
        .route("/forward/{port}", get(forward::upgrade))
        .with_state(state)
}

/// Marks a connection as arriving through a bridge (iroh) that only looks like loopback.
#[derive(Clone, Copy)]
struct Bridged;

/// Like [`router`] without `/forward`, but every connection counts as remote: the local token `Hello` is
/// refused and only the device handshake works. It has no `/forward` route: forwards reach the
/// daemon through their own transport entries.
pub(crate) fn bridge_router(state: UiState) -> Router {
    Router::new()
        .route("/ui", get(upgrade_ui))
        .with_state(state)
        .layer(axum::middleware::map_request(
            |mut request: axum::extract::Request| async move {
                request.extensions_mut().insert(Bridged);
                request
            },
        ))
}

async fn upgrade_ui(
    ws: WebSocketUpgrade,
    extensions: Extensions,
    State(state): State<UiState>,
) -> impl IntoResponse {
    // A missing peer address is treated as remote: the token path then fails closed.
    let loopback = peer_is_loopback(&extensions);
    ws.on_upgrade(move |socket| handle_connection(socket, loopback, state))
}

fn peer_is_loopback(extensions: &Extensions) -> bool {
    if extensions.get::<Bridged>().is_some() {
        return false;
    }
    extensions
        .get::<ConnectInfo<SocketAddr>>()
        .is_some_and(|ConnectInfo(addr)| addr.ip().is_loopback())
}

async fn handle_connection(socket: WebSocket, peer_is_loopback: bool, state: UiState) {
    let (mut sender, mut receiver) = socket.split();
    let Some(session) =
        authenticate::authenticate(&mut sender, &mut receiver, peer_is_loopback, &state).await
    else {
        return;
    };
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
            preview: Arc::clone(&state.preview),
            notify: Arc::clone(&state.notify),
            templates: Arc::clone(&state.templates),
            merge_queue: Arc::clone(&state.merge_queue),
            forge: Arc::clone(&state.forge),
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
            transfer: Arc::clone(&state.transfer),
            remote: Arc::clone(&state.remote),
            update: Arc::clone(&state.update),
            folders: Arc::clone(&state.folders),
            set_semantic_search: Arc::clone(&state.set_semantic_search),
            get_semantic_search: Arc::clone(&state.get_semantic_search),
            doctor: Arc::clone(&state.doctor),
            identity: state.identity.clone(),
            shutdown: state.shutdown.clone(),
        },
        Arc::clone(&state.archive_jobs),
    ));
    let mut events = Some(state.deps.bus.subscribe());
    let mut updates = Some(state.update.subscribe());
    serve_authenticated(
        &mut sender,
        &mut receiver,
        handler,
        session,
        Streams {
            events: &mut events,
            updates: &mut updates,
        },
    )
    .await;
}

/// Server-push sources of one connection.
struct Streams<'a> {
    events: &'a mut Option<Box<dyn kas_app::EventStream>>,
    updates: &'a mut Option<broadcast::Receiver<kas_app::UpdateStatus>>,
}

async fn serve_authenticated(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
    handler: Arc<Handler>,
    session: Session,
    streams: Streams<'_>,
) {
    let Streams { events, updates } = streams;
    // Serialize all outbound frames on this task, but run request handlers concurrently so one
    // slow provider call (for example set_permission_mode) never stalls list_agents / tail.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<ServerMessage>();
    let session = Arc::new(session);
    loop {
        tokio::select! {
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        dispatch_text(Arc::clone(&handler), Arc::clone(&session), out_tx.clone(), &text);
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
            status = next_update(updates) => {
                match status {
                    Some(status) => {
                        let event = kas_protocol::Event::UpdateStateChanged(mapping::update_status(&status));
                        if out_tx.send(ServerMessage::Event { event }).is_err() {
                            break;
                        }
                    }
                    None => *updates = None,
                }
            }
            event = next_bus_event(events) => {
                match event {
                    Some(app_event) => {
                        if revokes_session(&session, &app_event) {
                            break;
                        }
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

/// The next update status; `None` once the service is gone. A lagged receiver skips ahead:
/// every message carries the whole status.
async fn next_update(
    updates: &mut Option<broadcast::Receiver<kas_app::UpdateStatus>>,
) -> Option<kas_app::UpdateStatus> {
    let Some(receiver) = updates.as_mut() else {
        return std::future::pending().await;
    };
    loop {
        match receiver.recv().await {
            Ok(status) => return Some(status),
            Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(broadcast::error::RecvError::Closed) => return None,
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

/// Whether `event` revokes the device this session belongs to.
fn revokes_session(session: &Session, event: &kas_app::AppEvent) -> bool {
    match (session, event) {
        (Session::Device { key, .. }, kas_app::AppEvent::RemoteClientRevoked(revoked)) => {
            key == revoked
        }
        _ => false,
    }
}

fn dispatch_text(
    handler: Arc<Handler>,
    session: Arc<Session>,
    out_tx: mpsc::UnboundedSender<ServerMessage>,
    text: &str,
) {
    let Ok(message) = serde_json::from_str::<ClientMessage>(text) else {
        return;
    };
    match message {
        ClientMessage::Hello { .. }
        | ClientMessage::DeviceHello { .. }
        | ClientMessage::DeviceProof { .. }
        | ClientMessage::PairRequest { .. } => {}
        ClientMessage::Request { id, command } => {
            tokio::spawn(async move {
                let outcome = handler.handle_session(&session, command).await;
                let _ = out_tx.send(ServerMessage::Response { id, outcome });
            });
        }
    }
}
