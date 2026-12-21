//! Public mount surface for `kas-server`: auth + streamable HTTP `/mcp`.

use crate::app::McpApp;
use crate::auth::{TokenRegistry, ToolsetKind, auth_middleware};
use crate::exec_secrets::{ResolveHttp, resolve};
use crate::handler::McpHandler;
use axum::routing::post;
use axum::{Extension, Router, middleware};
use rmcp::transport::{
    StreamableHttpServerConfig,
    streamable_http_server::{session::local::LocalSessionManager, tower::StreamableHttpService},
};
use std::sync::Arc;

/// MCP HTTP surface: bearer auth and `/mcp` streamable HTTP.
///
/// Mount from `kas-server`:
/// ```ignore
/// let mcp = McpSurface::new(tokens, app);
/// let router = Router::new().merge(mcp.into_router()).merge(ui.router());
/// ```
///
/// Register each agent's bearer with [`TokenRegistry::insert`] before connect.
///
/// - [`McpSurface::into_router`] — both toolsets on one server (role checks in tools).
/// - [`McpSurface::into_router_for`] — only one toolset in `tools/list` (preferred per listener).
pub struct McpSurface {
    tokens: Arc<TokenRegistry>,
    app: McpApp,
    config: StreamableHttpServerConfig,
}

impl McpSurface {
    /// Builds a surface with default streamable-HTTP session settings.
    #[must_use]
    pub fn new(tokens: Arc<TokenRegistry>, app: McpApp) -> Self {
        Self {
            tokens,
            app,
            config: StreamableHttpServerConfig::default(),
        }
    }

    /// Overrides streamable HTTP server config (tests may prefer JSON responses).
    #[must_use]
    pub fn with_config(mut self, config: StreamableHttpServerConfig) -> Self {
        self.config = config;
        self
    }

    /// Shared token registry (register agents before they connect).
    #[must_use]
    pub fn tokens(&self) -> Arc<TokenRegistry> {
        Arc::clone(&self.tokens)
    }

    /// Router at `/mcp` with both toolsets; coordinator-only tools reject worker tokens.
    pub fn into_router(self) -> Router {
        self.mount(McpHandler::combined)
    }

    /// Router at `/mcp` exposing only the given toolset (cleaner `tools/list`).
    pub fn into_router_for(self, kind: ToolsetKind) -> Router {
        self.mount(move |tokens, app| McpHandler::for_kind(kind, tokens, app))
    }

    fn mount(
        self,
        handler: impl Fn(Arc<TokenRegistry>, McpApp) -> McpHandler + Send + Sync + Clone + 'static,
    ) -> Router {
        let factory_tokens = Arc::clone(&self.tokens);
        let app = self.app.clone();
        mount_mcp(&self.tokens, self.app, self.config, move || {
            Ok(handler(Arc::clone(&factory_tokens), app.clone()))
        })
    }
}

fn mount_mcp(
    tokens: &Arc<TokenRegistry>,
    app: McpApp,
    config: StreamableHttpServerConfig,
    factory: impl Fn() -> Result<McpHandler, std::io::Error> + Send + Sync + 'static,
) -> Router {
    let auth_tokens = Arc::clone(tokens);
    let service: StreamableHttpService<McpHandler, LocalSessionManager> =
        StreamableHttpService::new(factory, LocalSessionManager::default().into(), config);
    Router::new()
        .nest_service("/mcp", service)
        .route("/agent/secrets/resolve", post(resolve))
        .layer(Extension(ResolveHttp {
            tokens: Arc::clone(tokens),
            app,
        }))
        .layer(middleware::from_fn_with_state(auth_tokens, auth_middleware))
}
