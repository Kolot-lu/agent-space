//! Redirect command-process temp files into the project storage zone.

use super::CommandService;
use kas_domain::CommandId;

pub(super) async fn redirect_command_temp(
    service: &CommandService,
    id: CommandId,
    mut env: Vec<(String, String)>,
) -> Vec<(String, String)> {
    let Some(storage) = service.deps.storage.as_ref() else {
        return env;
    };
    let Ok(run) = service.get(service.scope_of(id), id) else {
        return env;
    };
    let Ok(Some(project)) = service.deps.projects.get(run.project()).await else {
        return env;
    };
    let agent_name = match run.agent() {
        Some(agent_id) => service
            .deps
            .agents
            .get(agent_id)
            .await
            .ok()
            .flatten()
            .map_or_else(|| "ui".into(), |agent| agent.name().as_str().to_owned()),
        None => "ui".into(),
    };
    let Ok(tmp) = storage.ensure_tmp(&project, &agent_name).await else {
        return env;
    };
    let value = tmp.to_string_lossy().into_owned();
    env.retain(|(key, _)| key != "TMPDIR" && key != "TEMP" && key != "TMP");
    env.push(("TMPDIR".into(), value.clone()));
    env.push(("TEMP".into(), value.clone()));
    env.push(("TMP".into(), value));
    env
}
