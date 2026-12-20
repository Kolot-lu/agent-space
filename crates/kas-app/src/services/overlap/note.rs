//! Coordinator note text for a newly seen overlapping pair.

use super::Overlap;

/// Paths shown in full before the remaining count is appended.
const NOTE_PATHS: usize = 2;

/// Builds the coordinator inbox note for one overlapping pair.
#[must_use]
pub(super) fn overlap_note(overlap: &Overlap) -> String {
    format!(
        "Tasks “{}” and “{}” both touch: {}. Consider ordering them or merging the work.",
        overlap.title_a,
        overlap.title_b,
        format_paths(&overlap.paths)
    )
}

fn format_paths(paths: &[String]) -> String {
    if paths.len() <= NOTE_PATHS {
        return paths.join(", ");
    }
    let shown = paths[..NOTE_PATHS].join(", ");
    let extra = paths.len() - NOTE_PATHS;
    format!("{shown} (+{extra} more)")
}
