//! Command queue UI commands: list, output, kill, cancel, move, limits, load.

use super::{Handler, capped_limit, done, failure};
use crate::mapping;
use kas_app::{AppError, CommandFilter, ProjectScope};
use kas_domain::{CommandId, CommandRun, CommandStatus, Killer};
use kas_protocol::{ApiError, CommandOutput, Outcome};

/// Default trailing lines when the client omits `tail`.
const DEFAULT_OUTPUT_TAIL: u32 = 200;

impl Handler {
    pub(super) async fn list_commands(
        &self,
        project: Option<&kas_protocol::ProjectId>,
        agent: Option<&kas_protocol::AgentId>,
        include_finished: bool,
    ) -> Outcome {
        let project = match parse_optional_project(project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let agent = match parse_optional_agent(agent) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        if let (Some(project), Some(agent)) = (project, agent)
            && let Err(err) = self.agents.get(ProjectScope::Project(project), agent).await
        {
            return failure(err);
        }
        let runs = self.commands.list(CommandFilter {
            project,
            agent,
            include_finished,
        });
        Outcome::Success {
            output: CommandOutput::Commands {
                commands: runs.iter().map(mapping::command_run).collect(),
            },
        }
    }

    pub(super) fn get_command_output(
        &self,
        id: &kas_protocol::CommandId,
        tail: Option<u32>,
    ) -> Outcome {
        with_parsed_id(id, |command_id| {
            let limit = capped_limit(tail.unwrap_or(DEFAULT_OUTPUT_TAIL));
            match self.commands.output(ProjectScope::Owner, command_id, limit) {
                Ok(lines) => Outcome::Success {
                    output: CommandOutput::CommandLines { lines },
                },
                Err(err) => failure(err),
            }
        })
    }

    pub(super) async fn kill_command(
        &self,
        id: &kas_protocol::CommandId,
        reason: Option<String>,
    ) -> Outcome {
        let command_id = match mapping::parse_command_id(id) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let reason = reason.unwrap_or_else(|| "killed from the UI".to_owned());
        map_run(
            self.commands
                .kill(ProjectScope::Owner, command_id, Killer::User, reason)
                .await,
        )
    }

    pub(super) fn cancel_command(&self, id: &kas_protocol::CommandId) -> Outcome {
        with_parsed_id(id, |command_id| {
            map_run(
                self.commands
                    .cancel(ProjectScope::Owner, command_id, Killer::User),
            )
        })
    }

    pub(super) fn move_command_to_front(&self, id: &kas_protocol::CommandId) -> Outcome {
        with_parsed_id(id, |command_id| {
            match self.commands.move_to_front(ProjectScope::Owner, command_id) {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
    }

    pub(super) async fn set_command_limits(&self, limits: &kas_protocol::CommandLimits) -> Outcome {
        match self
            .commands
            .set_limits(mapping::command_limits_in(limits))
            .await
        {
            Ok(()) => done(),
            Err(err) => failure(err),
        }
    }

    pub(super) fn get_system_load(&self) -> Outcome {
        let (load, running_heavy, limits) = self.commands.load();
        Outcome::Success {
            output: CommandOutput::SystemLoad {
                snapshot: mapping::system_load_snapshot(
                    &load,
                    running_heavy,
                    &limits,
                    count_queued(self),
                    self.commands.running_light(),
                ),
            },
        }
    }
}

fn count_queued(handler: &Handler) -> u32 {
    let runs = handler.commands.list(CommandFilter {
        project: None,
        agent: None,
        include_finished: true,
    });
    let mut queued = 0u32;
    for run in &runs {
        queued = match run.status() {
            CommandStatus::Queued { .. } => queued.saturating_add(1),
            _ => queued,
        };
    }
    queued
}

fn with_parsed_id(id: &kas_protocol::CommandId, op: impl FnOnce(CommandId) -> Outcome) -> Outcome {
    match mapping::parse_command_id(id) {
        Ok(command_id) => op(command_id),
        Err(error) => Outcome::Failure { error },
    }
}

fn map_run(result: Result<CommandRun, AppError>) -> Outcome {
    match result {
        Ok(run) => command_run_ok(&run),
        Err(err) => failure(err),
    }
}

fn command_run_ok(run: &CommandRun) -> Outcome {
    Outcome::Success {
        output: CommandOutput::CommandRun {
            run: mapping::command_run(run),
        },
    }
}

fn parse_optional_project(
    project: Option<&kas_protocol::ProjectId>,
) -> Result<Option<kas_domain::ProjectId>, ApiError> {
    project.map(mapping::parse_project_id).transpose()
}

fn parse_optional_agent(
    agent: Option<&kas_protocol::AgentId>,
) -> Result<Option<kas_domain::AgentId>, ApiError> {
    agent.map(mapping::parse_agent_id).transpose()
}
