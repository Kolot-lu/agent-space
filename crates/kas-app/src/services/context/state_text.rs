//! Budgeted rendering of the post-compaction state block.

/// Longest single item, in characters, before it is cut to one line.
const ITEM_CHARS: usize = 140;

/// One titled group of one-line items. Lower `rank` survives longer under budget pressure.
pub(super) struct Section {
    title: &'static str,
    rank: u8,
    items: Vec<String>,
}

impl Section {
    /// Section whose items are cut to one line each.
    pub(super) fn new(title: &'static str, rank: u8, items: Vec<String>) -> Self {
        Self {
            title,
            rank,
            items: items.into_iter().map(|item| one_line(&item)).collect(),
        }
    }
}

/// Fixed lines plus sections, rendered into at most `budget` bytes.
pub(super) struct StateText {
    pub(super) head: Vec<String>,
    pub(super) sections: Vec<Section>,
    pub(super) tail: String,
}

impl StateText {
    /// Renders the block, dropping the lowest-priority items first until it fits `budget` bytes.
    pub(super) fn render(mut self, budget: usize) -> String {
        loop {
            let text = self.text();
            if text.len() <= budget {
                return text;
            }
            if !self.drop_lowest() {
                return cut_bytes(&text, budget);
            }
        }
    }

    /// Removes the last item of the section with the highest rank. `false` when none is left.
    fn drop_lowest(&mut self) -> bool {
        let target = self
            .sections
            .iter_mut()
            .filter(|section| !section.items.is_empty())
            .max_by_key(|section| section.rank);
        target.is_some_and(|section| section.items.pop().is_some())
    }

    fn text(&self) -> String {
        let mut lines = self.head.clone();
        for section in self.sections.iter().filter(|s| !s.items.is_empty()) {
            lines.push(format!("{}:", section.title));
            lines.extend(section.items.iter().map(|item| format!("- {item}")));
        }
        lines.push(self.tail.clone());
        lines.join("\n")
    }
}

/// First line of `text`, whitespace collapsed, cut to [`ITEM_CHARS`] characters with `…`.
pub(super) fn one_line(text: &str) -> String {
    let first = text.lines().find(|line| !line.trim().is_empty());
    let joined = first
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if joined.chars().count() <= ITEM_CHARS {
        return joined;
    }
    let mut cut: String = joined.chars().take(ITEM_CHARS - 1).collect();
    cut.push('…');
    cut
}

/// Cuts `text` to at most `max` bytes without splitting a character.
pub(super) fn cut_bytes(text: &str, max: usize) -> String {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(files: usize, budget: usize) -> String {
        StateText {
            head: vec!["head".to_owned()],
            sections: vec![
                Section::new("Decisions", 30, vec!["keep the cache".to_owned()]),
                Section::new(
                    "Files",
                    50,
                    (0..files).map(|n| format!("src/file_{n}.rs")).collect(),
                ),
            ],
            tail: "tail".to_owned(),
        }
        .render(budget)
    }

    #[test]
    fn lowest_priority_items_drop_first() {
        let full = text(10, 4096);
        assert!(full.contains("file_9"), "{full}");
        let tight = text(10, 80);
        assert!(tight.contains("keep the cache"), "{tight}");
        assert!(!tight.contains("file_9"), "{tight}");
        assert!(tight.ends_with("tail"), "{tight}");
    }

    #[test]
    fn empty_sections_disappear() {
        let block = text(0, 4096);
        assert!(!block.contains("Files:"), "{block}");
    }

    #[test]
    fn items_are_one_line_and_cut_on_char_boundaries() {
        let cut = one_line(&format!("{}\nsecond line", "é".repeat(500)));
        assert!(cut.ends_with('…') && !cut.contains('\n'));
        assert_eq!(cut.chars().count(), ITEM_CHARS);
        assert_eq!(cut_bytes("aéb", 2), "a");
    }
}
