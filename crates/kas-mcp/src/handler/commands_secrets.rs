//! Parse, resolve and grant-request secrets for `run_command`.

use super::McpHandler;
use crate::auth::McpCaller;
use crate::tools::args::RunCommandArgs;
use kas_app::{AppError, ResolvedSecrets, RunCommandRequest, SecretOutcome, SecretRequest};
use kas_domain::{
    ChangeAuthor, ChangeKind, CommandClass, RepoId, RoleFilter, RoleName, SecretEnv, SecretName,
    WaitMode,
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

pub(super) fn run_request(
    caller: &McpCaller,
    args: RunCommandArgs,
    class: Option<CommandClass>,
    wait: WaitMode,
    secrets: ResolvedSecrets,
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
            command,
        })
        .await
    {
        Ok(SecretOutcome::Ready(resolved)) => RunSecrets::Ready(resolved),
        Ok(SecretOutcome::NotGranted { role, secrets }) => {
            grant_changeset(handler, caller, role, secrets).await
        }
        Err(err) => RunSecrets::App(err),
    }
}

fn parse_names(raw: &[String]) -> Result<Vec<SecretName>, String> {
    raw.iter()
        .map(|name| SecretName::new(name).map_err(|err| err.to_string()))
        .collect()
}

fn parse_env(raw: Option<&str>) -> Result<Option<SecretEnv>, String> {
    match raw {
        Some(value) => SecretEnv::new(value)
            .map(Some)
            .map_err(|err| err.to_string()),
        None => Ok(None),
    }
}

fn parse_repo(raw: Option<&str>) -> Result<Option<RepoId>, String> {
    match raw {
        Some(value) => value
            .parse()
            .map(Some)
            .map_err(|_| "error: invalid repo id".into()),
        None => Ok(None),
    }
}

async fn grant_changeset(
    handler: &McpHandler,
    caller: &McpCaller,
    role: RoleName,
    secrets: Vec<(kas_domain::SecretId, SecretName, RoleFilter)>,
) -> RunSecrets {
    let Some(changesets) = handler.app.changesets() else {
        return RunSecrets::Message("settings are not available".into());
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
    let sheet = match changesets
        .propose(
            caller.project_id,
            ChangeAuthor::Agent {
                agent: caller.agent_id,
            },
            reason,
            kinds,
        )
        .await
    {
        Ok(sheet) => sheet,
        Err(err) => return RunSecrets::App(err),
    };
    let name = secrets
        .first()
        .map_or("secret", |(_, name, _)| name.as_str());
    RunSecrets::Message(format!(
        "secret {name} is not granted to role {}; asked the user (changeset {}). Retry after it is applied.",
        role.as_str(),
        sheet.id()
    ))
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
