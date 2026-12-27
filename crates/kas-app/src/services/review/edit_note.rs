//! The text of the note about a changed task.

use kas_domain::Task;
use std::fmt::Write as _;

/// Lines a description may have to be compared line by line.
const DIFF_LINES_MAX: usize = 400;

/// What changed from `before` to `task`: both titles, and for the description the new text
/// or the changed lines, whichever is shorter.
pub(super) fn changed_note(before: &Task, task: &Task) -> String {
    let (old_title, title) = (before.title().as_str(), task.title().as_str());
    let mut body = format!("Your task \"{title}\" ({}) was changed.", task.id());
    if old_title != title {
        let _ = write!(body, "\nOld title: {old_title}\nNew title: {title}");
    }
    let (old, new) = (&before.spec().description, &task.spec().description);
    if old != new {
        match changed_lines(old, new).filter(|diff| diff.len() < new.len()) {
            Some(diff) => {
                let _ = write!(body, "\nChanged lines of the description:\n{diff}");
            }
            None => {
                let _ = write!(body, "\nNew description:\n{new}");
            }
        }
    }
    body
}

/// Removed lines marked `-`, added ones `+`. `None` for texts too long to compare.
fn changed_lines(old: &str, new: &str) -> Option<String> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    if old.len() > DIFF_LINES_MAX || new.len() > DIFF_LINES_MAX {
        return None;
    }
    // common[a][b]: lines the texts share from line `a` of the old and `b` of the new on.
    let mut common = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for a in (0..old.len()).rev() {
        for b in (0..new.len()).rev() {
            common[a][b] = if old[a] == new[b] {
                common[a + 1][b + 1] + 1
            } else {
                common[a + 1][b].max(common[a][b + 1])
            };
        }
    }
    let (mut a, mut b) = (0, 0);
    let mut lines = Vec::new();
    while a < old.len() || b < new.len() {
        if a < old.len() && b < new.len() && old[a] == new[b] {
            a += 1;
            b += 1;
        } else if a < old.len() && (b == new.len() || common[a + 1][b] >= common[a][b + 1]) {
            lines.push(format!("- {}", old[a]));
            a += 1;
        } else {
            lines.push(format!("+ {}", new[b]));
            b += 1;
        }
    }
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::changed_lines;

    #[test]
    fn only_the_lines_that_differ_are_listed() {
        let diff = changed_lines("one\ntwo\nthree", "one\n2\nthree\nfour");

        assert_eq!(diff.as_deref(), Some("- two\n+ 2\n+ four"));
    }
}
