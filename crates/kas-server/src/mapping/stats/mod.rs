//! Model stats mapping. Tokens only; durations as milliseconds.

use kas_domain::{ModelHint, ModelStats, ModelStatsRow, SizeDurations, StatsWindow};
use kas_protocol::{
    ModelHintDto, ModelStatsDto, ModelStatsRowDto, SizeDurationsDto, StatsWindowDto,
};

/// Maps model stats onto the wire DTO.
#[must_use]
pub(crate) fn model_stats(stats: &ModelStats) -> ModelStatsDto {
    ModelStatsDto {
        rows: stats.rows.iter().map(model_stats_row).collect(),
        hints: stats.hints.iter().map(model_hint).collect(),
        unattributed: stats.unattributed,
    }
}

fn model_stats_row(row: &ModelStatsRow) -> ModelStatsRowDto {
    ModelStatsRowDto {
        provider: row.provider.as_str().to_owned(),
        model: row.model.clone(),
        role: row.role.as_str().to_owned(),
        tasks: row.tasks,
        first_pass_percent: row.first_pass_percent,
        rework_avg: row.rework_avg,
        active_avg: size_durations(row.active_avg),
        active_estimated: row.active_estimated,
        tokens_per_task: row.tokens_per_task,
    }
}

fn size_durations(value: SizeDurations) -> SizeDurationsDto {
    SizeDurationsDto {
        s: value.s.map(millis),
        m: value.m.map(millis),
        l: value.l.map(millis),
    }
}

fn millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn model_hint(hint: &ModelHint) -> ModelHintDto {
    ModelHintDto {
        role: hint.role.as_str().to_owned(),
        suggested_provider: hint.suggested.0.as_str().to_owned(),
        suggested_model: hint.suggested.1.clone(),
        current_provider: hint.current.0.as_str().to_owned(),
        current_model: hint.current.1.clone(),
        suggested_tokens_per_task: hint.tokens_per_task.0,
        current_tokens_per_task: hint.tokens_per_task.1,
        suggested_first_pass: hint.first_pass.0,
        current_first_pass: hint.first_pass.1,
    }
}

/// Maps a window DTO onto the domain window.
#[must_use]
pub(crate) fn stats_window_in(window: StatsWindowDto) -> StatsWindow {
    match window {
        StatsWindowDto::Last7Days => StatsWindow::Last7Days,
        StatsWindowDto::Last30Days => StatsWindow::Last30Days,
        StatsWindowDto::All => StatsWindow::All,
    }
}
