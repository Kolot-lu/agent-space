//! Token budgeting for context packs.

use super::pack::{PackItem, PackSection, PackSectionKind};
use crate::{TaskId, tokens};
use time::OffsetDateTime;

const TASK_SHARE_PCT: u32 = 40;
const RULES_SHARE_PCT: u32 = 15;
const MESSAGES_SHARE_PCT: u32 = 10;

/// Fits `candidates` into `budget` using fill priority Task > Rules > Messages > Records > Overview > Modules > `CodeMap`.
///
/// `fit_pack` trusts `budget` (clamping belongs to the caller). The task section is always present.
#[must_use]
pub fn fit_pack(
    task: TaskId,
    budget: u32,
    mut candidates: Vec<PackSection>,
    now: OffsetDateTime,
) -> super::pack::ContextPack {
    let mut remaining = budget;
    let mut filled: Vec<PackSection> = Vec::new();

    let task_items = take_kind(&mut candidates, PackSectionKind::Task);
    let task_cap = share(budget, TASK_SHARE_PCT).min(remaining);
    let task_section = fit_task(task_items, task_cap);
    remaining = remaining.saturating_sub(task_section.tokens);
    filled.push(task_section);

    remaining = fill_capped(
        &mut filled,
        take_kind(&mut candidates, PackSectionKind::Rules),
        PackSectionKind::Rules,
        share(budget, RULES_SHARE_PCT),
        remaining,
    );
    remaining = fill_capped(
        &mut filled,
        take_kind(&mut candidates, PackSectionKind::Messages),
        PackSectionKind::Messages,
        share(budget, MESSAGES_SHARE_PCT),
        remaining,
    );
    remaining = fill_capped(
        &mut filled,
        take_kind(&mut candidates, PackSectionKind::Skills),
        PackSectionKind::Skills,
        remaining,
        remaining,
    );
    for kind in [
        PackSectionKind::Records,
        PackSectionKind::Overview,
        PackSectionKind::Modules,
    ] {
        remaining = fill_capped(
            &mut filled,
            take_kind(&mut candidates, kind),
            kind,
            remaining,
            remaining,
        );
    }
    fill_capped(
        &mut filled,
        take_kind(&mut candidates, PackSectionKind::CodeMap),
        PackSectionKind::CodeMap,
        remaining,
        remaining,
    );

    let mut sections: Vec<PackSection> = filled
        .into_iter()
        .filter(|section| section.kind == PackSectionKind::Task || !section.items.is_empty())
        .collect();
    sections.sort_by_key(|section| display_order(section.kind));
    let tokens = sections.iter().map(|section| section.tokens).sum();
    super::pack::ContextPack {
        task,
        budget,
        tokens,
        sections,
        notes: Vec::new(),
        built_at: now,
    }
}

fn display_order(kind: PackSectionKind) -> u8 {
    match kind {
        PackSectionKind::Task => 0,
        PackSectionKind::Overview => 1,
        PackSectionKind::Modules => 2,
        PackSectionKind::CodeMap => 3,
        PackSectionKind::Records => 4,
        PackSectionKind::Rules => 5,
        PackSectionKind::Messages => 6,
        PackSectionKind::Skills => 7,
    }
}

fn share(budget: u32, percent: u32) -> u32 {
    budget.saturating_mul(percent) / 100
}

fn take_kind(candidates: &mut [PackSection], kind: PackSectionKind) -> Vec<PackItem> {
    let mut items = Vec::new();
    for section in candidates {
        if section.kind == kind {
            items.append(&mut section.items);
        }
    }
    items
}

fn fit_task(items: Vec<PackItem>, cap: u32) -> PackSection {
    let mut kept = Vec::new();
    let mut used: u32 = 0;
    let mut dropped: u32 = 0;
    let mut cut = false;
    for item in items {
        if cut {
            dropped = dropped.saturating_add(1);
            continue;
        }
        let room = cap.saturating_sub(used);
        if item.tokens <= room {
            used = used.saturating_add(item.tokens);
            kept.push(item);
            continue;
        }
        cut = true;
        if room == 0 {
            dropped = dropped.saturating_add(1);
            continue;
        }
        let mut truncated = item;
        truncate_item(&mut truncated, room);
        if truncated.text.is_empty() {
            dropped = dropped.saturating_add(1);
        } else {
            used = used.saturating_add(truncated.tokens);
            kept.push(truncated);
        }
    }
    PackSection {
        kind: PackSectionKind::Task,
        items: kept,
        tokens: used,
        dropped,
    }
}

fn fill_capped(
    filled: &mut Vec<PackSection>,
    items: Vec<PackItem>,
    kind: PackSectionKind,
    cap: u32,
    remaining: u32,
) -> u32 {
    let mut left = remaining;
    let mut used: u32 = 0;
    let mut kept = Vec::new();
    let mut dropped: u32 = 0;
    for item in items {
        if item.tokens <= left && used.saturating_add(item.tokens) <= cap {
            left = left.saturating_sub(item.tokens);
            used = used.saturating_add(item.tokens);
            kept.push(item);
        } else {
            dropped = dropped.saturating_add(1);
        }
    }
    if !kept.is_empty() || dropped > 0 {
        filled.push(PackSection {
            kind,
            items: kept,
            tokens: used,
            dropped,
        });
    }
    left
}

fn truncate_item(item: &mut PackItem, max_tokens: u32) {
    if item.tokens <= max_tokens {
        return;
    }
    item.text = truncate_with_ellipsis(&item.text, max_tokens);
    item.tokens = tokens::estimate(&item.text);
}

fn truncate_with_ellipsis(text: &str, max_tokens: u32) -> String {
    if max_tokens == 0 {
        return String::new();
    }
    if tokens::estimate(text) <= max_tokens {
        return text.to_owned();
    }
    let ellipsis = '…';
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push(ellipsis);
        if tokens::estimate(&candidate) <= max_tokens {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    out.push(ellipsis);
    if tokens::estimate(&out) <= max_tokens {
        out
    } else {
        ellipsis.to_string()
    }
}
