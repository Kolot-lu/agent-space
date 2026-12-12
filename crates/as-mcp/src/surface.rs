//! Public mount surface for `as-server`: auth + streamable HTTP `/mcp`.

use crate::app::McpApp;
use crate::auth::{TokenRegistry, ToolsetKind, auth_middleware};
use crate::handler::McpHandler;
use axum::{Router, middleware};
use rmcp::transport::{
    StreamableHttpServerConfig,
    streamable_http_server::{session::local::LocalSessionManager, tower::StreamableHttpService},
};
use std::sync::Arc;

/// MCP HTTP surface: bearer auth and `/mcp` streamable HTTP.
///
/// Mount from `as-server`:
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
        let auth_tokens = Arc::clone(&self.tokens);
        let factory_tokens = Arc::clone(&self.tokens);
        let app = self.app;
        let service: StreamableHttpService<McpHandler, LocalSessionManager> =
            StreamableHttpService::new(
                move || {
                    Ok(McpHandler::combined(
                        Arc::clone(&factory_tokens),
                        app.clone(),
                    ))
                },
                LocalSessionManager::default().into(),
                self.config,
            );
        Router::new()
            .nest_service("/mcp", service)
            .layer(middleware::from_fn_with_state(auth_tokens, auth_middleware))
    }

    /// Router at `/mcp` exposing only the given toolset (cleaner `tools/list`).
    pub fn into_router_for(self, kind: ToolsetKind) -> Router {
        let auth_tokens = Arc::clone(&self.tokens);
        let factory_tokens = Arc::clone(&self.tokens);
        let app = self.app;
        let service: StreamableHttpService<McpHandler, LocalSessionManager> =
            StreamableHttpService::new(
                move || {
                    Ok(McpHandler::for_kind(
                        kind,
                        Arc::clone(&factory_tokens),
                        app.clone(),
                    ))
                },
                LocalSessionManager::default().into(),
                self.config,
            );
        Router::new()
            .nest_service("/mcp", service)
            .layer(middleware::from_fn_with_state(auth_tokens, auth_middleware))
    }
}
