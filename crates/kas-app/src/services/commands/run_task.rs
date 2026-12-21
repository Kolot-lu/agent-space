//! Per-run output reader, progress throttle and exit handling.

use super::CommandService;
use super::notify::{kill_prompt, result_prompt, should_result_notify};
use super::state::LiveProcess;
use crate::ports::ProgressParser;
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{AgentId, CommandId, CommandRun, CommandStep, Killer};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

const PROGRESS_MIN_INTERVAL: Duration = Duration::from_secs(1);
pub(super) fn spawn_run_task(service: Arc<CommandService>, id: CommandId, process: LiveProcess) {
    tokio::spawn(async move {
        let parser = {
            let state = service.lock_state();
            let argv = state
                .runs
                .get(&id)
                .map_or_default(|run| run.argv().to_vec());
            drop(state);
            service.deps.parsers.for_argv(&argv)
        };
        read_output_loop(&service, id, process.as_ref(), parser).await;
        let exit = process.wait().await;
        finish_run(&service, id, exit).await;
    });
}

async fn read_output_loop(
    service: &CommandService,
    id: CommandId,
    process: &dyn crate::ports::RunningProcess,
    mut parser: Option<Box<dyn ProgressParser>>,
) {
    loop {
        let Some(line) = process.next_line().await else {
            break;
        };
        let progress = parser.as_mut().and_then(|p| p.feed(&line));
        let publish = {
            let mut state = service.lock_state();
            if state
                .runs
                .get(&id)
                .is_none_or(|run| run.status().is_finished())
            {
                break;
            }
            let line = state
                .redactors
                .get(&id)
                .map_or(line.clone(), |redactor| redactor.redact(&line).into_owned());
            state.push_output_line(id, line);
            if let Some(progress) = progress {
                let now_instant = Instant::now();
                let should_publish = state
                    .last_progress_at
                    .get(&id)
                    .is_none_or(|at| now_instant.duration_since(*at) >= PROGRESS_MIN_INTERVAL);
                let snapshot = state.runs.get_mut(&id).map(|run| {
                    run.set_progress(progress);
                    should_publish.then(|| run.clone())
                });
                if should_publish {
                    state.last_progress_at.insert(id, now_instant);
                }
                snapshot.flatten()
            } else {
                None
            }
        };
        if let Some(run) = publish {
            service.deps.bus.publish(AppEvent::CommandSaved { run });
        }
    }
}

async fn finish_run(service: &CommandService, id: CommandId, exit: AppResult<i32>) {
    let now = service.deps.clock.now();
    let exit_step = match exit {
        Ok(code) => CommandStep::Exit { code },
        Err(err) => CommandStep::Fail {
            message: plain_fail_message(&err),
        },
    };
    let (just_finished, kill) = {
        let mut state = service.lock_state();
        state.processes.remove(&id);
        state.last_progress_at.remove(&id);
        state.redactors.remove(&id);
        state.secrets.remove(&id);
        let kill = state.take_kill_request(id);
        let step = match &kill {
            Some((by, reason)) => CommandStep::Kill {
                by: by.clone(),
                reason: reason.clone(),
            },
            None => exit_step,
        };
        match state.finish(id, step, now) {
            Ok(snapshot) => (snapshot, kill),
            Err(err) => {
                tracing::warn!(%id, %err, "command finish transition failed");
                (None, None)
            }
        }
    };
    if let Some(run) = just_finished {
        service
            .deps
            .bus
            .publish(AppEvent::CommandSaved { run: run.clone() });
        service.on_run_finished(run.clone(), kill).await;
        if let Some(storage) = &service.deps.storage {
            storage.schedule_scan(run.project());
        }
    }
}

pub(super) async fn fail_before_start(service: &CommandService, id: CommandId, message: String) {
    let now = service.deps.clock.now();
    let run = {
        let mut state = service.lock_state();
        state.starting.remove(&id);
        state.queue.retain(|queued| *queued != id);
        state.envs.remove(&id);
        state.secrets.remove(&id);
        state.redactors.remove(&id);
        match state.finish(id, CommandStep::Fail { message }, now) {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => return,
            Err(err) => {
                tracing::warn!(%id, %err, "command fail transition failed");
                return;
            }
        }
    };
    service
        .deps
        .bus
        .publish(AppEvent::CommandSaved { run: run.clone() });
    deliver_result_notify(service, &run).await;
}

pub(super) async fn deliver_result_notify(service: &CommandService, run: &CommandRun) {
    if !should_result_notify(run) {
        return;
    }
    let Some(agent) = run.agent() else {
        return;
    };
    let id = run.id();
    let last_lines = {
        let state = service.lock_state();
        state.output_tail(id, 8)
    };
    let body = result_prompt(run, &last_lines);
    deliver_once(service, NotifySet::Result, agent, id, body).await;
}

pub(super) async fn deliver_kill_notify(
    service: &CommandService,
    run: &CommandRun,
    by: &Killer,
    reason: &str,
) {
    let Some(agent) = run.agent() else {
        return;
    };
    let id = run.id();
    let body = kill_prompt(id, by, reason);
    deliver_once(service, NotifySet::Kill, agent, id, body).await;
}

enum NotifySet {
    Result,
    Kill,
}

async fn deliver_once(
    service: &CommandService,
    which: NotifySet,
    agent: AgentId,
    id: CommandId,
    body: String,
) {
    {
        let mut state = service.lock_state();
        let set: &mut HashSet<CommandId> = match which {
            NotifySet::Result => &mut state.result_notified,
            NotifySet::Kill => &mut state.kill_notified,
        };
        if !set.insert(id) {
            return;
        }
    }
    if service
        .deps
        .agents
        .get(agent)
        .await
        .ok()
        .flatten()
        .is_none()
    {
        return;
    }
    if let Err(err) = service
        .deps
        .deliverer
        .deliver_inbox_prompt(agent, body)
        .await
    {
        tracing::warn!(%agent, %err, "command notify failed");
        let mut state = service.lock_state();
        match which {
            NotifySet::Result => {
                state.result_notified.remove(&id);
            }
            NotifySet::Kill => {
                state.kill_notified.remove(&id);
            }
        }
    }
}

pub(super) fn plain_fail_message(err: &AppError) -> String {
    match err {
        AppError::Runtime(message) | AppError::Validation(message) | AppError::Busy(message) => {
            message.clone()
        }
        other => other.to_string(),
    }
}

pub(super) async fn start_process(service: Arc<CommandService>, id: CommandId) {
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
