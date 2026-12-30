//! Command-run and system-load DTOs.

use kas_app::ports::{CommandLimits as AppLimits, SystemLoad as AppLoad};
use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, CommandClass, CommandLimits, CommandOrigin, CommandProgress, CommandRun,
    CommandStatus, Killer, QueueReason, SystemLoad, SystemLoadSnapshot, WaitMode,
};

use super::time::unix_millis;

/// Maps a domain command run to the wire DTO.
#[must_use]
pub(crate) fn command_run(run: &domain::CommandRun) -> CommandRun {
    CommandRun {
        id: wire::CommandId::new(run.id().to_string()),
        project: wire::ProjectId::new(run.project().to_string()),
        agent: run.agent().map(|id| wire::AgentId::new(id.to_string())),
        origin: command_origin(run.origin()),
        argv: run.argv().to_vec(),
        cwd: run.cwd().display().to_string(),
        class: command_class(run.class()),
        wait: wait_mode(run.wait()),
        status: command_status(run.status()),
        progress: run.progress().map(command_progress),
        queued_at: unix_millis(run.queued_at()),
        started_at: run.started_at().map(unix_millis),
        finished_at: run.finished_at().map(unix_millis),
        peak_rss_bytes: run.peak_rss_bytes(),
        light_lane: run.light_lane().then_some(true),
        task: run.task().map(|id| wire::TaskId::new(id.to_string())),
        agent_name: run.agent_name().map(str::to_owned),
        description: run.description().map(str::to_owned),
    }
}

/// Maps an app load sample to the wire DTO.
#[must_use]
pub(crate) fn system_load(load: &AppLoad) -> SystemLoad {
    SystemLoad {
        ram_used_percent: load.ram_used_percent,
        ram_total_bytes: load.ram_total_bytes,
        ram_available_bytes: load.ram_available_bytes,
        swap_used_percent: load.swap_used_percent,
        cpu_percent: load.cpu_percent,
        sampled_at: unix_millis(load.sampled_at),
    }
}

/// Maps app command limits to the wire DTO.
#[must_use]
pub(super) fn command_limits(limits: &AppLimits) -> CommandLimits {
    CommandLimits {
        heavy_cap: limits.heavy_cap,
        min_ram_available_percent: limits.min_ram_available_percent,
        max_cpu_percent: limits.max_cpu_percent,
        act_ram_percent: limits.act_ram_percent,
        memory_policy: memory_policy(limits.memory_policy),
    }
}

/// Maps wire command limits into the app port type.
#[must_use]
pub(crate) fn command_limits_in(limits: &CommandLimits) -> AppLimits {
    AppLimits {
        heavy_cap: limits.heavy_cap,
        min_ram_available_percent: limits.min_ram_available_percent,
        max_cpu_percent: limits.max_cpu_percent,
        act_ram_percent: limits.act_ram_percent,
        memory_policy: memory_policy_in(limits.memory_policy),
    }
}

fn memory_policy(policy: kas_app::MemoryPolicy) -> wire::MemoryPolicy {
    match policy {
        kas_app::MemoryPolicy::Warn => wire::MemoryPolicy::Warn,
        kas_app::MemoryPolicy::Ask => wire::MemoryPolicy::Ask,
        kas_app::MemoryPolicy::Auto => wire::MemoryPolicy::Auto,
    }
}

fn memory_policy_in(policy: wire::MemoryPolicy) -> kas_app::MemoryPolicy {
    match policy {
        wire::MemoryPolicy::Warn => kas_app::MemoryPolicy::Warn,
        wire::MemoryPolicy::Ask => kas_app::MemoryPolicy::Ask,
        wire::MemoryPolicy::Auto => kas_app::MemoryPolicy::Auto,
    }
}

/// Maps a load sample plus queue pressure into the wire snapshot DTO.
#[must_use]
pub(crate) fn system_load_snapshot(
    load: &AppLoad,
    running_heavy: u32,
    limits: &AppLimits,
    queued: u32,
    running_light: u32,
) -> SystemLoadSnapshot {
    SystemLoadSnapshot {
        load: system_load(load),
        running_heavy,
        limits: command_limits(limits),
        queued,
        running_light: (running_light > 0).then_some(running_light),
    }
}

fn command_origin(origin: domain::CommandOrigin) -> CommandOrigin {
    match origin {
        domain::CommandOrigin::RunCommand => CommandOrigin::RunCommand,
        domain::CommandOrigin::AcpTerminal => CommandOrigin::AcpTerminal,
        domain::CommandOrigin::Observed => CommandOrigin::Observed,
    }
}

fn command_class(class: domain::CommandClass) -> CommandClass {
    match class {
        domain::CommandClass::Test => CommandClass::Test,
        domain::CommandClass::E2e => CommandClass::E2e,
        domain::CommandClass::Build => CommandClass::Build,
        domain::CommandClass::Server => CommandClass::Server,
        domain::CommandClass::Other => CommandClass::Other,
    }
}

fn wait_mode(wait: domain::WaitMode) -> WaitMode {
    match wait {
        domain::WaitMode::Notify => WaitMode::Notify,
        domain::WaitMode::Detached => WaitMode::Detached,
    }
}

fn command_progress(progress: &domain::CommandProgress) -> CommandProgress {
    match progress {
        domain::CommandProgress::Tests {
            passed,
            failed,
            skipped,
            total,
        } => CommandProgress::Tests {
            passed: *passed,
            failed: *failed,
            skipped: *skipped,
            total: *total,
        },
        domain::CommandProgress::Build { done, total } => CommandProgress::Build {
            done: *done,
            total: *total,
        },
    }
}

fn queue_reason(reason: domain::QueueReason) -> QueueReason {
    match reason {
        domain::QueueReason::HeavyCap { running, cap } => QueueReason::HeavyCap { running, cap },
        domain::QueueReason::Memory { used_percent } => QueueReason::Memory { used_percent },
        domain::QueueReason::Load { load_percent } => QueueReason::Load { load_percent },
        domain::QueueReason::Disk { free_percent } => QueueReason::Disk { free_percent },
    }
}

fn killer(by: &domain::Killer) -> Killer {
    match by {
        domain::Killer::User => Killer::User,
        domain::Killer::Guard => Killer::Guard,
        domain::Killer::Coordinator(id) => Killer::Coordinator(wire::AgentId::new(id.to_string())),
        domain::Killer::Agent(id) => Killer::Agent(wire::AgentId::new(id.to_string())),
    }
}

fn command_status(status: &domain::CommandStatus) -> CommandStatus {
    match status {
        domain::CommandStatus::Queued { position, reason } => CommandStatus::Queued {
            position: *position,
            reason: queue_reason(*reason),
        },
        domain::CommandStatus::Running { pid } => CommandStatus::Running { pid: *pid },
        domain::CommandStatus::Exited { code } => CommandStatus::Exited { code: *code },
        domain::CommandStatus::Failed { message } => CommandStatus::Failed {
            message: message.clone(),
        },
        domain::CommandStatus::Killed { by, reason } => CommandStatus::Killed {
            by: killer(by),
            reason: reason.clone(),
        },
        domain::CommandStatus::Cancelled { by } => CommandStatus::Cancelled { by: killer(by) },
    }
}
