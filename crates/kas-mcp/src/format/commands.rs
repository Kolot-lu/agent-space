//! Command run and system-load formatting.

use crate::format::summary::truncate;
use kas_app::ports::{BackgroundGate, CommandLimits, PauseReason, ResourceView, SystemLoad};
use kas_domain::{CommandProgress, CommandRun, CommandStatus, QueueReason};

/// Short status line for `run_command` / `command_status`.
#[must_use]
pub(crate) fn format_command_status_line(run: &CommandRun) -> String {
    match run.status() {
        CommandStatus::Queued { position, reason } => match reason {
            QueueReason::HeavyCap { running, cap } => {
                format!("queued #{position}: {running} of {cap} heavy running")
            }
            QueueReason::Memory { used_percent } => {
                format!("queued #{position}: RAM {used_percent} %")
            }
            QueueReason::Load { load_percent } => {
                format!("queued #{position}: CPU {load_percent} %")
            }
            QueueReason::Disk { free_percent } => {
                format!("queued #{position}: disk {free_percent} %")
            }
        },
        CommandStatus::Running { .. } if run.light_lane() => "running in the light lane".into(),
        CommandStatus::Running { .. } => "running".into(),
        CommandStatus::Exited { code } => format!("exited {code}"),
        CommandStatus::Failed { message } => format!("failed: {}", truncate(message, 80)),
        CommandStatus::Killed { reason, .. } => format!("killed: {}", truncate(reason, 80)),
        CommandStatus::Cancelled { .. } => "cancelled".into(),
    }
}

/// One-line command run summary for `list_commands`.
#[must_use]
pub(crate) fn format_command_run(run: &CommandRun) -> String {
    let argv = run.argv().join(" ");
    let agent = run.agent().map_or_else(|| "-".into(), |id| id.to_string());
    format!(
        "id={} agent={} class={:?} {} argv={}",
        run.id(),
        agent,
        run.class(),
        format_command_status_line(run),
        truncate(&argv, 80)
    )
}

/// Multi-line system load snapshot for `get_system_load`.
#[must_use]
pub(crate) fn format_system_load(
    load: &SystemLoad,
    (running_heavy, running_light): (u32, u32),
    limits: &CommandLimits,
    queued: u32,
    view: &ResourceView,
) -> String {
    let light = match running_light {
        0 => String::new(),
        count => format!(" light lane={count}"),
    };
    format!(
        "ram={}% available={} cpu={}% heavy={}/{}{light} queued={}\n{}",
        load.ram_used_percent,
        load.ram_available_bytes,
        load.cpu_percent,
        running_heavy,
        limits.heavy_cap,
        queued,
        format_resources_load_line(view)
    )
}

/// Profile and background gate line appended to `get_system_load`.
#[must_use]
pub(crate) fn format_resources_load_line(view: &ResourceView) -> String {
    let background = match &view.background {
        BackgroundGate::Run { threads } => format!("running ({threads} threads)"),
        BackgroundGate::Paused { reason } => {
            format!("paused ({})", pause_reason_text(reason))
        }
    };
    format!(
        "profile: {} ({}) · heavy cap {} · background: {background}",
        view.budget.profile.as_str(),
        view.budget.source.as_str(),
        view.budget.heavy_cap,
    )
}

fn pause_reason_text(reason: &PauseReason) -> &'static str {
    match reason {
        PauseReason::OnBattery => "on battery",
        PauseReason::CpuBusy { .. } => "CPU busy",
        PauseReason::MemoryLow { .. } => "memory low",
        PauseReason::HeavyRunning { .. } => "heavy running",
    }
}

/// Progress fragment for `command_status`.
#[must_use]
pub(crate) fn format_command_progress(progress: &CommandProgress) -> String {
    match progress {
        CommandProgress::Tests {
            passed,
            failed,
            skipped,
            total,
        } => match total {
            Some(total) => format!("tests {passed}/{failed}/{skipped} of {total}"),
            None => format!("tests {passed}/{failed}/{skipped}"),
        },
        CommandProgress::Build { done, total } => match total {
            Some(total) => format!("build {done}/{total}"),
            None => format!("build {done}"),
        },
    }
}
