//! Inject resolved secrets into a command environment.

use super::CommandService;
use crate::services::secrets::ResolvedSecrets;
use crate::{AppError, AppResult};
use kas_domain::{CommandId, Redactor};
use std::borrow::Cow;
use std::sync::Arc;

impl CommandService {
    /// Binds the project redactor used for every output line.
    pub fn bind_redaction(&self, redaction: Arc<crate::services::secrets::SecretRedaction>) {
        *crate::services::lock(&self.redaction) = Some(redaction);
    }

    pub(super) fn redaction(&self) -> Option<Arc<crate::services::secrets::SecretRedaction>> {
        crate::services::lock(&self.redaction).clone()
    }
}

/// Masks one output line with the run redactor, then the project redactor.
pub(super) fn mask_output_line(
    line: String,
    run: Option<&Redactor>,
    project: Option<&Redactor>,
) -> String {
    let after_run = match run {
        Some(redactor) => redactor.redact(&line),
        None => Cow::Borrowed(line.as_str()),
    };
    let after_project = match project {
        Some(redactor) => redactor.redact(&after_run),
        None => Cow::Borrowed(after_run.as_ref()),
    };
    match after_project {
        Cow::Borrowed(_) if matches!(after_run, Cow::Borrowed(_)) => line,
        masked => masked.into_owned(),
    }
}

/// Masks `line` with the run redactor and the project redactor.
pub(super) async fn mask_run_line(service: &CommandService, id: CommandId, line: String) -> String {
    let (run, project) = {
        let state = service.lock_state();
        (
            state.redactors.get(&id).cloned(),
            state.runs.get(&id).map(kas_domain::CommandRun::project),
        )
    };
    let project = match (service.redaction(), project) {
        (Some(redaction), Some(project)) => redaction.ensure(project).await.ok(),
        _ => None,
    };
    mask_output_line(line, run.as_ref(), project.as_deref())
}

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
