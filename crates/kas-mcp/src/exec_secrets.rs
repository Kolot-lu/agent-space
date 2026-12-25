//! `POST /agent/secrets/resolve` for `kas exec`. Values leave only in the 200 body.

use crate::app::McpApp;
use crate::auth::{McpCaller, TokenRegistry, extract_bearer};
use crate::handler::commands_secrets::{parse_env, parse_names, parse_repo, request_secret_grant};
use axum::Json;
use axum::body::Bytes;
use axum::extract::Extension;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use kas_app::{AppError, SecretOutcome, SecretRequest};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Shared handles for the resolve route. The auth middleware stays on [`TokenRegistry`].
#[derive(Clone)]
pub(crate) struct ResolveHttp {
    /// Bearer registry used to recover the caller after middleware.
    pub tokens: Arc<TokenRegistry>,
    /// Application services.
    pub app: McpApp,
}

#[derive(Debug, Deserialize)]
struct ResolveBody {
    names: Vec<String>,
    env: Option<String>,
    repo: Option<String>,
    /// Folder `kas exec` runs in; picks the repo when `repo` is absent.
    #[serde(default)]
    cwd: Option<std::path::PathBuf>,
    command: Option<String>,
}

/// Resolves secret values for the calling agent. Never logs the body.
pub(crate) async fn resolve(
    Extension(state): Extension<ResolveHttp>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(caller) = caller_of(&state.tokens, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match handle_resolve(&state.app, &caller, &body).await {
        Ok(response) => response,
        Err(err) => error_response(&err),
    }
}

fn caller_of(tokens: &TokenRegistry, headers: &HeaderMap) -> Option<McpCaller> {
    extract_bearer(headers).and_then(|token| tokens.resolve(token))
}

async fn handle_resolve(
    app: &McpApp,
    caller: &McpCaller,
    body: &[u8],
) -> Result<Response, AppError> {
    let parsed = parse_body(body)?;
    let Some(secrets) = app.secrets() else {
        return Err(AppError::Validation("secrets are not available".into()));
    };
    match secrets
        .resolve(SecretRequest {
            project: caller.project_id,
            agent: Some(caller.agent_id),
            names: parsed.names,
            env: parsed.env,
            repo: parsed.repo,
            cwd: parsed.cwd,
            command: parsed.command,
        })
        .await?
    {
        SecretOutcome::Ready(resolved) => Ok(ready_response(&resolved)),
        SecretOutcome::NotGranted { role, secrets } => {
            let ask = request_secret_grant(app, caller, role, secrets).await?;
            Ok(pending_response(&ask.changeset, &ask.message))
        }
    }
}

struct ParsedResolve {
    names: Vec<kas_domain::SecretName>,
    env: Option<kas_domain::SecretEnv>,
    repo: Option<kas_domain::RepoId>,
    cwd: Option<std::path::PathBuf>,
    command: Option<String>,
}

fn parse_body(body: &[u8]) -> Result<ParsedResolve, AppError> {
    let raw: ResolveBody = serde_json::from_slice(body)
        .map_err(|_| AppError::Validation("invalid resolve body".into()))?;
    let names = parse_names(&raw.names).map_err(AppError::Validation)?;
    let env = parse_env(raw.env.as_deref()).map_err(AppError::Validation)?;
    let repo = parse_repo(raw.repo.as_deref()).map_err(AppError::Validation)?;
    Ok(ParsedResolve {
        names,
        env,
        repo,
        cwd: raw.cwd,
        command: raw.command,
    })
}

fn ready_response(resolved: &kas_app::ResolvedSecrets) -> Response {
    let mut values = BTreeMap::new();
    for (name, value) in resolved.iter() {
        values.insert(name.as_str().to_owned(), value.expose().to_owned());
    }
    (StatusCode::OK, Json(json!({ "values": values }))).into_response()
}

fn pending_response(changeset: &str, message: &str) -> Response {
    (
        StatusCode::ACCEPTED,
        Json(json!({ "changeset": changeset, "message": message })),
    )
        .into_response()
}

fn error_response(err: &AppError) -> Response {
    let status = match err {
        AppError::NotFound { .. } => StatusCode::NOT_FOUND,
        AppError::Storage(_) | AppError::Provider(_) | AppError::Runtime(_) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
        AppError::Domain(_)
        | AppError::AlreadyExists { .. }
        | AppError::Validation(_)
        | AppError::Busy(_)
        | AppError::Conflict(_)
        | AppError::Cancelled(_) => StatusCode::BAD_REQUEST,
    };
    (status, Json(json!({ "error": err.to_string() }))).into_response()
}
