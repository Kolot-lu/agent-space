//! Inject resolved secrets into a command environment.

use super::CommandService;
use crate::services::secrets::ResolvedSecrets;
use crate::{AppError, AppResult};
use kas_domain::CommandId;

/// Adds secret values after `env`. A name already present in `env` is rejected.
pub(super) fn merge_secret_env(
    mut env: Vec<(String, String)>,
    secrets: &ResolvedSecrets,
) -> AppResult<Vec<(String, String)>> {
    reject_name_clash(&env, secrets)?;
    for (name, value) in secrets.iter() {
        env.push((name.as_str().to_owned(), value.expose().to_owned()));
    }
    Ok(env)
}

/// Redirects temp vars, then appends secrets. Stores the run redactor.
pub(super) async fn spawn_env(
    service: &CommandService,
    id: CommandId,
    env: Vec<(String, String)>,
    secrets: &ResolvedSecrets,
) -> AppResult<Vec<(String, String)>> {
    {
        let mut state = service.lock_state();
        state.redactors.insert(id, secrets.redactor());
    }
    let env = super::temp::redirect_command_temp(service, id, env).await;
    merge_secret_env(env, secrets)
}

pub(super) fn reject_name_clash(
    env: &[(String, String)],
    secrets: &ResolvedSecrets,
) -> AppResult<()> {
    for (name, _) in secrets.iter() {
        if env.iter().any(|(key, _)| key == name.as_str()) {
            return Err(AppError::Validation(format!(
                "secret {} clashes with env",
                name.as_str()
            )));
        }
    }
    Ok(())
}
