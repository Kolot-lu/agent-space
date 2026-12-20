//! Shared `list_secrets` tool for coordinator and worker.

use crate::format;
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve;
use crate::tools::args::ListSecretsArgs;
use kas_domain::{Project, RepoId, Secret, SecretEnv, SecretScope};

#[tool_router(router = secrets_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists secret names for the caller's project. Values are never included.
    #[tool(
        description = "List secret names for this project (no values). Optional repo id and env."
    )]
    async fn list_secrets(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListSecretsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = resolve::caller_from_ctx(&ctx, &self.tokens)?;
        let Some(secrets) = self.app.secrets() else {
            return Ok(format::text_err("secrets are not available"));
        };
        let repo = match parse_opt_repo(args.repo.as_deref()) {
            Ok(id) => id,
            Err(text) => return Ok(format::text_err(text)),
        };
        let env = match parse_opt_env(args.env.as_deref()) {
            Ok(env) => env,
            Err(text) => return Ok(format::text_err(text)),
        };
        let listed = secrets.list(caller.project_id, repo, env).await;
        let project = self.app.projects().get(caller.project_id).await;
        match (listed, project) {
            (Ok(items), Ok(project)) => Ok(format::map_app_result(Ok(items), |items| {
                format::text_lines_or_empty(
                    "(no secrets)",
                    items.iter().map(|secret| format_secret(secret, &project)),
                )
            })),
            (Err(err), _) | (_, Err(err)) => Ok(format::app_err(&err)),
        }
    }
}

fn parse_opt_repo(raw: Option<&str>) -> Result<Option<RepoId>, String> {
    match raw {
        Some(raw) => raw
            .parse()
            .map(Some)
            .map_err(|_| "error: invalid repo id".to_owned()),
        None => Ok(None),
    }
}

fn parse_opt_env(raw: Option<&str>) -> Result<Option<SecretEnv>, String> {
    match raw {
        Some(raw) => SecretEnv::new(raw)
            .map(Some)
            .map_err(|err| format!("error: {err}")),
        None => Ok(None),
    }
}

fn format_secret(secret: &Secret, project: &Project) -> String {
    format!(
        "{} [{}] {} — {}",
        secret.name().as_str(),
        secret.env().as_str(),
        scope_label(secret.scope(), project),
        secret.description()
    )
}

fn scope_label(scope: SecretScope, project: &Project) -> String {
    match scope {
        SecretScope::Project => "project".to_owned(),
        SecretScope::Repo { repo } => {
            let name = project
                .repos()
                .iter()
                .find(|item| item.id() == repo)
                .map_or_else(|| repo.to_string(), |item| item.name().as_str().to_owned());
            format!("repo:{name}")
        }
    }
}
