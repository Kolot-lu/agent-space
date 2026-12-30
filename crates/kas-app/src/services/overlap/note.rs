//! Coordinator note text for a newly seen overlapping pair.

use super::Overlap;

/// Paths shown in full before the remaining count is appended.
const NOTE_PATHS: usize = 2;

/// Pairs a digest names before it only counts the rest.
const NOTE_PAIRS: usize = 8;

/// Builds the one coordinator inbox note of a check: the pair itself when there is one,
/// else a list.
#[must_use]
pub(super) fn overlaps_note(overlaps: &[&Overlap]) -> String {
    match overlaps {
        [] => String::new(),
        [only] => pair_note(only),
        many => {
            let mut lines = vec![format!(
                "{} pairs of tasks touch the same files:",
                many.len()
            )];
            lines.extend(many.iter().take(NOTE_PAIRS).map(|overlap| {
                format!(
                    "- “{}” and “{}”: {}",
                    overlap.title_a,
                    overlap.title_b,
                    format_paths(&overlap.paths)
                )
            }));
            if many.len() > NOTE_PAIRS {
                lines.push(format!("- and {} more pairs", many.len() - NOTE_PAIRS));
            }
            lines.push("Consider ordering them or merging the work.".to_owned());
            lines.join("\n")
        }
    }
}

fn pair_note(overlap: &Overlap) -> String {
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
