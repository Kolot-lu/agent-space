//! Shared `list_secrets` and `propose_secret` tools for coordinator and worker.

use crate::format;
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve;
use crate::tools::args::{ListSecretsArgs, ProposeSecretArgs};
use kas_app::SecretProposal;
use kas_domain::{
    ChangeAuthor, ItemStatus, Project, RepoId, Secret, SecretEnv, SecretName, SecretScope,
    SecretValue,
};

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

    /// Proposes a secret (or a new value for one) for the user to approve in Changes.
    #[tool(
        description = "Propose a secret for local work, or a new value for an existing one (same name, env and repo). Local/test credentials only, never production keys. The user approves it in Changes; the value is stored hidden and never shown back. Agents cannot delete secrets."
    )]
    async fn propose_secret(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ProposeSecretArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = resolve::caller_from_ctx(&ctx, &self.tokens)?;
        let Some(changesets) = self.app.changesets() else {
            return Ok(format::text_err("settings are not available"));
        };
        let project = match self.app.projects().get(caller.project_id).await {
            Ok(project) => project,
            Err(err) => return Ok(format::app_err(&err)),
        };
        let (proposal, value) = match parse_proposal(args, &project) {
            Ok(parsed) => parsed,
            Err(text) => return Ok(format::text_err(text)),
        };
        let name = proposal.name.clone();
        let author = ChangeAuthor::Agent {
            agent: caller.agent_id,
        };
        let proposed = changesets
            .propose_secret(caller.project_id, author, proposal, value)
            .await;
        Ok(format::map_app_result(proposed, |sheet| {
            let pending = sheet
                .items()
                .iter()
                .any(|item| matches!(item.status(), ItemStatus::Pending));
            let state = if pending {
                "waiting for the user's approval in Changes"
            } else {
                "applied"
            };
            format::text_ok(format!(
                "proposed secret {name} (changeset {}): {state}. Use it after it is applied.",
                sheet.id()
            ))
        }))
    }
}

fn parse_proposal(
    args: ProposeSecretArgs,
    project: &Project,
) -> Result<(SecretProposal, SecretValue), String> {
    let name = SecretName::new(args.name).map_err(|err| format!("error: {err}"))?;
    let value = SecretValue::new(args.value).map_err(|err| format!("error: {err}"))?;
    let env = args
        .env
        .map_or_else(|| Ok(SecretEnv::default_env()), SecretEnv::new)
        .map_err(|err| format!("error: {err}"))?;
    let scope = match args.repo.as_deref() {
        None => SecretScope::Project,
        Some(raw) => SecretScope::Repo {
            repo: repo_by_name_or_id(raw, project)?,
        },
    };
    let proposal = SecretProposal {
        name,
        description: args.description,
        scope,
        env,
        reason: args.reason,
    };
    Ok((proposal, value))
}

fn repo_by_name_or_id(raw: &str, project: &Project) -> Result<RepoId, String> {
    if let Some(repo) = project
        .repos()
        .iter()
        .find(|repo| repo.name().as_str() == raw)
    {
        return Ok(repo.id());
    }
    parse_opt_repo(Some(raw))?.ok_or_else(|| "error: invalid repo id".to_owned())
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
