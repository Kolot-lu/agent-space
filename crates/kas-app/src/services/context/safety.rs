//! The project's safety rules, carried in full at the top of every pack.
//!
//! The Rules section lists titles only and shares the budget with everything else. A rule
//! that must hold before the first action has to arrive with its text, ahead of the task.

use super::text::pack_item;
use crate::services::RuleView;
use kas_domain::{MemoryRecordId, PackItem, PackSource, TaskId, without_import_source};

/// An active rule with this tag is a safety rule.
const SAFETY_TAG: &str = "safety";
/// So is one titled like this: rule-file import takes the section heading as the title.
const SAFETY_TITLES: [&str; 3] = ["hard rules", "safety", "safety rules"];
const HEADER: &str = "Safety rules of this project. They hold from your first action:";
/// Most characters all safety rules may take together.
const MAX_CHARS: usize = 2000;
/// Pack budget tokens per character the rules may take (about an eighth of the budget).
const BUDGET_TOKENS_PER_CHAR: usize = 2;
/// Each rule gets at least this much, however many there are.
const MIN_RULE_CHARS: usize = 160;

/// Splits off the safety rules, keeping the order of both halves.
pub(super) fn split_safety(views: Vec<RuleView>) -> (Vec<RuleView>, Vec<RuleView>) {
    views.into_iter().partition(is_safety)
}

fn is_safety(view: &RuleView) -> bool {
    let title = view.record.title().trim();
    view.record
        .tags()
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case(SAFETY_TAG))
        || SAFETY_TITLES
            .iter()
            .any(|known| title.eq_ignore_ascii_case(known))
}

/// Header plus one item per rule, within a size that follows the pack budget. Short rules
/// stay whole, a rule that does not fit says where to read the rest, rules left out are
/// counted.
pub(super) fn safety_items(views: &[RuleView], task: TaskId, budget: u32) -> Vec<PackItem> {
    if views.is_empty() {
        return Vec::new();
    }
    let budget = usize::try_from(budget).unwrap_or(usize::MAX);
    let total = (budget / BUDGET_TOKENS_PER_CHAR).min(MAX_CHARS);
    let texts: Vec<String> = views.iter().map(rule_text).collect();
    let lengths: Vec<usize> = texts.iter().map(|text| text.chars().count()).collect();
    let mut items = vec![pack_item(HEADER.to_owned(), PackSource::Task(task))];
    let mut left_out = 0;
    for ((view, text), room) in views.iter().zip(texts).zip(allot(&lengths, total)) {
        if room == 0 {
            left_out += 1;
            continue;
        }
        let id = view.record.id();
        items.push(pack_item(clip(text, room, id), PackSource::Record(id)));
    }
    if left_out > 0 {
        let line = format!("({left_out} more safety rules: search_memory kinds=[\"rule\"])");
        items.push(pack_item(line, PackSource::Task(task)));
    }
    items
}

/// Characters for each rule, zero when nothing useful fits. The shortest are served first,
/// so what they do not need goes to the longer ones.
fn allot(lengths: &[usize], total: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lengths.len()).collect();
    order.sort_by_key(|&index| lengths[index]);
    let mut rooms = vec![0; lengths.len()];
    let mut remaining = total;
    for (served, &index) in order.iter().enumerate() {
        let share = (remaining / (order.len() - served)).max(MIN_RULE_CHARS);
        let room = lengths[index].min(share).min(remaining);
        if room < lengths[index].min(MIN_RULE_CHARS) {
            continue;
        }
        rooms[index] = room;
        remaining -= room;
    }
    rooms
}

/// The rule's own lines, without blank ones and the import source.
fn rule_text(view: &RuleView) -> String {
    let title = view.record.title().trim();
    let body = without_import_source(view.record.body());
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .collect();
    match lines.as_slice() {
        [] => format!("- {title}"),
        [line] => format!("- {}", line.trim_start()),
        _ => format!("- {title}:\n  {}", lines.join("\n  ")),
    }
}

/// `text` within `room` characters; a cut text points at the full record.
fn clip(text: String, room: usize, id: MemoryRecordId) -> String {
    if text.chars().count() <= room {
        return text;
    }
    let pointer = format!("… (rest: get_memory_record {id})");
    let keep = room.saturating_sub(pointer.chars().count());
    let mut cut: String = text.chars().take(keep).collect();
    cut.push_str(&pointer);
    cut
}
