//! Spawn the OS process for an admitted command id.

use super::CommandService;
use super::run_task::{fail_before_start, plain_fail_message, spawn_run_task};
use super::state::LiveProcess;
use crate::AppEvent;
use kas_domain::{CommandId, CommandStep};
use std::sync::Arc;

pub(super) async fn start_process(service: Arc<CommandService>, id: CommandId) {
    if service.is_stopping() {
        service.lock_state().starting.remove(&id);
        return;
    }
    let (argv, cwd, env, secrets) = {
        let mut state = service.lock_state();
        let Some(run) = state.runs.get(&id) else {
            state.starting.remove(&id);
            return;
        };
        let argv = run.argv().to_vec();
        let cwd = run.cwd().to_path_buf();
        let env = state.envs.remove(&id).unwrap_or_default();
        let secrets = state.secrets.remove(&id).unwrap_or_default();
        (argv, cwd, env, secrets)
    };
    let env = match super::secrets::spawn_env(service.as_ref(), id, env, &secrets).await {
        Ok(merged) => merged,
        Err(err) => {
            fail_before_start(&service, id, plain_fail_message(&err)).await;
            return;
        }
    };
    match service.deps.runner.spawn(&argv, &cwd, &env).await {
        Ok(process) => {
            let process: LiveProcess = Arc::from(process);
            let pid = process.pid();
            let now = service.deps.clock.now();
            let outcome = {
                let mut state = service.lock_state();
                state.starting.remove(&id);
                let started = match state.runs.get_mut(&id) {
                    Some(run) if !run.status().is_finished() => {
                        if let Err(err) = run.apply(CommandStep::Start { pid }, now) {
                            tracing::warn!(%id, %err, "command start transition failed");
                            None
                        } else {
                            Some(run.clone())
                        }
                    }
                    _ => None,
                };
                if let Some(snapshot) = started {
                    state.processes.insert(id, Arc::clone(&process));
                    Some(snapshot)
                } else {
                    None
                }
            };
            match outcome {
                Some(snapshot) => {
                    service
                        .deps
                        .bus
                        .publish(AppEvent::CommandSaved { run: snapshot });
                    service.record(id).await;
                    spawn_run_task(service, id, process);
                }
                None => {
                    let _ = process.kill_tree().await;
                }
            }
        }
        Err(err) => fail_before_start(&service, id, plain_fail_message(&err)).await,
    }
}
