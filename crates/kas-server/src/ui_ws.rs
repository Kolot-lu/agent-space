//! Axum WebSocket upgrade and authenticated connection loop for `/ui`.

mod auth_device;
mod auth_token;
mod authenticate;
mod fit;
mod forward;
mod frames;
mod live;
mod maintenance;

use crate::DaemonIdentity;
use crate::MemoryService;
use crate::ShutdownHandle;
use crate::doctor::DoctorRunner;
use crate::forward::ForwardAdmission;
use crate::handle::Handler;
use axum::Router;
use axum::extract::ws::{WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::Extensions;
use axum::response::IntoResponse;
use axum::routing::get;
use futures_util::StreamExt;
use kas_app::{
    AgentService, AutonomyService, ChangesetService, CheckpointService, CommandService,
    ContextService, CoordinatorService, DataService, Deps, ForgeService, LimitService,
    MailboxService, MergeQueueService, ModelCatalogService, NotifyService, OnboardingService,
    OverlapService, PanicService, PlanService, PreviewService, ProviderSetupService,
    QuestionService, RemoteAccessService, ReportService, ResourceGovernor, ReviewService,
    ReviewerService, RulesService, SecretsService, SettingsService, StatsService, StorageService,
    TemplateService, TimelineService, ToolingService, TransferService, UpdateService, UsageService,
};
use std::net::SocketAddr;
use std::sync::Arc;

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
    pub(crate) sessions: Arc<kas_app::SessionService>,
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
    let Some((session, mismatch)) =
        authenticate::authenticate(&mut sender, &mut receiver, peer_is_loopback, &state).await
    else {
        return;
    };
    let _client = state.shutdown.client_connected(matches!(
        session,
        crate::handle::Session::Local { app: true }
    ));
    if mismatch {
        maintenance::serve(&mut sender, &mut receiver, &state, &session).await;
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
            sessions: Arc::clone(&state.sessions),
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
    live::serve(
        &mut sender,
        &mut receiver,
        handler,
        session,
        live::Streams {
            events: &mut events,
            updates: &mut updates,
        },
    )
    .await;
}
