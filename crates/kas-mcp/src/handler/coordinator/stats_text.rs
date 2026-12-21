//! Compact text for coordinator `get_model_stats`. Tokens only.

use kas_domain::{ModelHint, ModelStats, ModelStatsRow, RoleName};

/// One line per row, then hint lines.
#[must_use]
pub(super) fn format_model_stats(stats: &ModelStats, role: Option<&RoleName>) -> String {
    let mut lines = Vec::new();
    for row in stats.rows.iter().filter(|row| matches_role(row, role)) {
        lines.push(row_line(row));
    }
    if lines.is_empty() {
        lines.push("(no model stats)".into());
    }
    if stats.unattributed > 0 {
        lines.push(format!(
            "{} finished tasks without token data are not shown.",
            stats.unattributed
        ));
    }
    for hint in stats.hints.iter().filter(|hint| hint_role(hint, role)) {
        lines.push(hint_line(hint));
    }
    lines.join("\n")
}

fn matches_role(row: &ModelStatsRow, role: Option<&RoleName>) -> bool {
    role.is_none_or(|wanted| row.role == *wanted)
}

fn hint_role(hint: &ModelHint, role: Option<&RoleName>) -> bool {
    role.is_none_or(|wanted| hint.role == *wanted)
}

fn row_line(row: &ModelStatsRow) -> String {
    format!(
        "{} · {} · {} · {} · {:.0}% · {:.1} · {}",
        row.provider.as_str(),
        row.model,
        row.role.as_str(),
        row.tasks,
        row.first_pass_percent,
        row.rework_avg,
        row.tokens_per_task
    )
}

fn hint_line(hint: &ModelHint) -> String {
    let current = hint.tokens_per_task.1;
    let suggested = hint.tokens_per_task.0;
    let fewer = if current == 0 {
        0.0
    } else {
        100.0 - kas_domain::token_percent(suggested, current)
    };
    format!(
        "for {}: {} {} uses {:.0} % fewer tokens per task with similar first-pass ({:.0} % vs {:.0} %)",
        hint.role.as_str(),
        hint.suggested.0.as_str(),
        hint.suggested.1,
        fewer,
        hint.first_pass.0,
        hint.first_pass.1
    )
}
