//! Parse, resolve and grant-request secrets for `run_command` and `kas exec`.

use super::McpHandler;
use crate::app::McpApp;
use crate::auth::McpCaller;
use crate::tools::args::RunCommandArgs;
use kas_app::{AppError, ResolvedSecrets, RunCommandRequest, SecretOutcome, SecretRequest};
use kas_domain::{
    ChangeAuthor, ChangeKind, CommandClass, RepoId, RoleFilter, RoleName, SecretEnv, SecretId,
    SecretName, TaskId, WaitMode,
};
use std::path::PathBuf;

/// Outcome of resolving `run_command` secrets: values, a user-facing line, or an app error.
pub(super) enum RunSecrets {
    /// Inject these values into the child process.
    Ready(ResolvedSecrets),
    /// Return this line to the agent (parse failure, missing service, or grant request).
    Message(String),
    /// Map this application error onto the MCP reply.
    App(AppError),
}

/// Changeset opened because a role is missing a grant.
pub(crate) struct GrantAsk {
    /// Changeset id as a string.
    pub changeset: String,
    /// User-facing line naming the secret, role and changeset.
    pub message: String,
}

pub(super) fn run_request(
    caller: &McpCaller,
    args: RunCommandArgs,
    class: Option<CommandClass>,
    wait: WaitMode,
    secrets: ResolvedSecrets,
    task: Option<TaskId>,
) -> RunCommandRequest {
    RunCommandRequest {
        project: caller.project_id,
        agent: Some(caller.agent_id),
        argv: args.argv,
        cwd: args.cwd.map(PathBuf::from),
        class,
        wait,
        env: args
            .env
            .into_iter()
            .map(|pair| (pair.key, pair.value))
            .collect(),
        secrets,
        task,
        description: args.description,
    }
}

pub(super) async fn resolve_run_secrets(
    handler: &McpHandler,
    caller: &McpCaller,
    args: &RunCommandArgs,
) -> RunSecrets {
    let Some(raw_names) = args.secrets.as_ref() else {
        return RunSecrets::Ready(ResolvedSecrets::empty());
    };
    let names = match parse_names(raw_names) {
        Ok(names) => names,
        Err(message) => return RunSecrets::Message(message),
    };
    let env = match parse_env(args.secret_env.as_deref()) {
        Ok(env) => env,
        Err(message) => return RunSecrets::Message(message),
    };
    let repo = match parse_repo(args.secret_repo.as_deref()) {
        Ok(repo) => repo,
        Err(message) => return RunSecrets::Message(message),
    };
    let Some(secrets) = handler.app.secrets() else {
        return RunSecrets::Message("secrets are not available".into());
    };
    let command = Some(args.argv.join(" "));
    match secrets
        .resolve(SecretRequest {
            project: caller.project_id,
            agent: Some(caller.agent_id),
            names,
            env,
            repo,
            cwd: args.cwd.as_deref().map(PathBuf::from),
            command,
        })
        .await
    {
        Ok(SecretOutcome::Ready(resolved)) => RunSecrets::Ready(resolved),
        Ok(SecretOutcome::NotGranted { role, secrets }) => {
            grant_or_message(&handler.app, caller, role, secrets).await
        }
        Err(err) => RunSecrets::App(err),
    }
}

/// Opens a grant changeset for `NotGranted` secrets.
///
/// # Errors
/// Changeset propose failures.
pub(crate) async fn request_secret_grant(
    app: &McpApp,
    caller: &McpCaller,
    role: RoleName,
    secrets: Vec<(SecretId, SecretName, RoleFilter)>,
) -> Result<GrantAsk, AppError> {
    let Some(changesets) = app.changesets() else {
        return Err(AppError::Validation("settings are not available".into()));
    };
    let kinds = secrets
        .iter()
        .map(|(id, name, from)| ChangeKind::SetSecretRoles {
            secret: *id,
            name: name.clone(),
            from: from.clone(),
            roles: grant_roles(from, &role),
        })
        .collect();
    let reason = format!("grant secrets to role {}", role.as_str());
    let sheet = changesets
        .propose(
            caller.project_id,
            ChangeAuthor::Agent {
                agent: caller.agent_id,
            },
            reason,
            kinds,
        )
        .await?;
    let name = secrets
        .first()
        .map_or("secret", |(_, name, _)| name.as_str());
    Ok(GrantAsk {
        changeset: sheet.id().to_string(),
        message: format!(
            "secret {name} is not granted to role {}; asked the user (changeset {}). Retry after it is applied.",
            role.as_str(),
            sheet.id()
        ),
    })
}

async fn grant_or_message(
    app: &McpApp,
    caller: &McpCaller,
    role: RoleName,
    secrets: Vec<(SecretId, SecretName, RoleFilter)>,
) -> RunSecrets {
    if app.changesets().is_none() {
        return RunSecrets::Message("settings are not available".into());
    }
    match request_secret_grant(app, caller, role, secrets).await {
        Ok(ask) => RunSecrets::Message(ask.message),
        Err(err) => RunSecrets::App(err),
    }
}

pub(crate) fn parse_names(raw: &[String]) -> Result<Vec<SecretName>, String> {
    raw.iter()
        .map(|name| SecretName::new(name).map_err(|err| err.to_string()))
        .collect()
}

pub(crate) fn parse_env(raw: Option<&str>) -> Result<Option<SecretEnv>, String> {
    match raw {
        Some(value) => SecretEnv::new(value)
            .map(Some)
            .map_err(|err| err.to_string()),
        None => Ok(None),
    }
}

pub(crate) fn parse_repo(raw: Option<&str>) -> Result<Option<RepoId>, String> {
    match raw {
        Some(value) => value
            .parse()
            .map(Some)
            .map_err(|_| "error: invalid repo id".into()),
        None => Ok(None),
    }
}

fn grant_roles(from: &RoleFilter, role: &RoleName) -> RoleFilter {
    match from {
        RoleFilter::All => RoleFilter::All,
        RoleFilter::Roles(roles) => {
            let mut next = roles.clone();
            if !next.iter().any(|item| item == role) {
                next.push(role.clone());
            }
            RoleFilter::Roles(next)
        }
    }
}
