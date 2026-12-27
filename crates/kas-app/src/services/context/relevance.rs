//! Which symbols have something to do with a task: its words, then the areas its role works in.

use kas_domain::{Symbol, SymbolKind, Task};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Words that say nothing about which code a task touches. Sorted for `binary_search`; shorter
/// words than three letters are dropped anyway.
const STOP_WORDS: &[&str] = &[
    "about", "add", "after", "again", "all", "also", "and", "any", "are", "been", "before", "but",
    "can", "cannot", "does", "done", "each", "fix", "for", "from", "had", "has", "have", "how",
    "into", "its", "make", "more", "must", "new", "not", "now", "one", "only", "other", "our",
    "out", "over", "project", "seen", "should", "show", "some", "test", "tests", "than", "that",
    "the", "their", "them", "then", "there", "these", "they", "this", "those", "too", "two", "use",
    "used", "very", "want", "wanted", "was", "were", "what", "when", "where", "which", "while",
    "who", "why", "will", "with", "without", "would", "you",
];
/// A match in the signature or doc counts for less than one in the path or name.
const WEAK_WEIGHT: f64 = 0.4;
/// Lift for code in a folder the task's role has worked in before.
const ROLE_BOOST: f64 = 1.5;
/// Matches scoring below this share of the best one are noise.
const CUTOFF: f64 = 0.4;

/// Stemmed words of a task, numbered alphabetically so scores add up alike on every run.
pub(super) struct TaskTerms {
    ids: HashMap<String, usize>,
    /// Whether the term of each number is in the title.
    in_title: Vec<bool>,
}

impl TaskTerms {
    pub(super) fn of(task: &Task) -> Self {
        let spec = task.spec();
        let rest = std::iter::once(&spec.description)
            .chain(&spec.steps)
            .chain(&spec.acceptance);
        Self::from_texts(task.title().as_str(), rest.map(String::as_str))
    }

    fn from_texts<'a>(title: &str, rest: impl Iterator<Item = &'a str>) -> Self {
        let title = terms(title);
        let mut all: BTreeSet<String> = title.iter().cloned().collect();
        for text in rest {
            all.extend(terms(text));
        }
        let in_title = all.iter().map(|term| title.contains(term)).collect();
        let ids = all.into_iter().zip(0..).collect();
        Self { ids, in_title }
    }
}

/// A symbol and how much it has to do with the task; zero means nothing.
pub(super) struct Scored {
    pub(super) symbol: Symbol,
    pub(super) score: f64,
    /// A `mod` line, a constant or test code: listed only after real code.
    pub(super) filler: bool,
}

/// The task terms one symbol holds, by number, and whether its path or name does.
type Hits = Vec<(usize, bool)>;

/// Scores every symbol: real code first, best first; equal scores keep the code-map rank.
///
/// Unrelated symbols score zero. `role_area` lists folders the task's role works in.
pub(super) fn rank(symbols: Vec<Symbol>, task: &TaskTerms, role_area: &[String]) -> Vec<Scored> {
    let mut counts = vec![0; task.in_title.len()];
    let mut word = String::new();
    let hits: Vec<Hits> = symbols
        .iter()
        .map(|symbol| {
            let hits = hits_of(symbol, task, &mut word);
            for &(term, _) in &hits {
                counts[term] += 1;
            }
            hits
        })
        .collect();
    let total = symbols.len();
    let mut scored: Vec<Scored> = symbols
        .into_iter()
        .zip(hits)
        .map(|(symbol, hits)| {
            let mut score = text_score(&hits, task, &counts, total);
            if role_area.iter().any(|folder| under(&symbol.path, folder)) {
                score *= ROLE_BOOST;
            }
            let filler = is_filler(&symbol);
            Scored {
                symbol,
                score,
                filler,
            }
        })
        .collect();
    let best = scored
        .iter()
        .filter(|item| !item.filler)
        .map(|item| item.score)
        .fold(0.0, f64::max);
    let floor = best * CUTOFF;
    for item in &mut scored {
        if item.score < floor {
            item.score = 0.0;
        }
    }
    scored.sort_by(|left, right| {
        left.filler
            .cmp(&right.filler)
            .then_with(|| right.score.total_cmp(&left.score))
            .then_with(|| right.symbol.rank.total_cmp(&left.symbol.rank))
            .then_with(|| left.symbol.path.cmp(&right.symbol.path))
            .then_with(|| left.symbol.line_start.cmp(&right.symbol.line_start))
    });
    scored
}

/// Whether `path` sits inside `folder`.
pub(super) fn under(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn is_filler(symbol: &Symbol) -> bool {
    matches!(symbol.kind, SymbolKind::Module | SymbolKind::Const)
        || symbol.path.split('/').any(|part| part == "tests")
        || symbol.path.contains(".test.")
        || symbol.qualified.split("::").any(|part| part == "tests")
}

/// One shared word is chance unless it is a rare word of the title found in a path or name.
fn text_score(hits: &[(usize, bool)], task: &TaskTerms, counts: &[usize], total: usize) -> f64 {
    let rare = (total / 20).max(3);
    let (mut score, mut strong, mut title_hit) = (0.0, 0_u32, false);
    for &(term, in_name) in hits {
        let weight = if in_name {
            strong += 1;
            1.0
        } else {
            WEAK_WEIGHT
        };
        let count = counts[term].max(1);
        title_hit |= in_name && task.in_title[term] && count <= rare;
        score += weight * (1.0 + ratio(total, count)).ln();
    }
    if title_hit || (strong > 0 && hits.len() > 1) {
        score
    } else {
        0.0
    }
}

fn ratio(total: usize, count: usize) -> f64 {
    let narrow = |value: usize| f64::from(u32::try_from(value).unwrap_or(u32::MAX));
    narrow(total) / narrow(count)
}

/// Looks each word of `symbol` up among the task terms only.
fn hits_of(symbol: &Symbol, task: &TaskTerms, word: &mut String) -> Hits {
    let mut hits = Hits::new();
    let doc = symbol.doc.as_deref().unwrap_or_default();
    for (text, in_name) in [
        (symbol.path.as_str(), true),
        (symbol.qualified.as_str(), true),
        (symbol.signature.as_str(), false),
        (doc, false),
    ] {
        for_each_word(text, word, |found| {
            if let Some(&term) = task.ids.get(stem(found))
                && says_something(found)
            {
                hits.push((term, in_name));
            }
        });
    }
    // One hit per term, the one from the path or name if there is one.
    hits.sort_unstable_by_key(|&(term, in_name)| (term, !in_name));
    hits.dedup_by_key(|&mut (term, _)| term);
    hits
}

/// Visits the lowercased words of prose, paths and identifiers; `word` is the scratch buffer.
fn for_each_word(text: &str, word: &mut String, mut visit: impl FnMut(&str)) {
    word.clear();
    let mut after_lower = false;
    for ch in text.chars() {
        let part = ch.is_alphanumeric();
        if !part || (after_lower && ch.is_uppercase()) {
            visit(word);
            word.clear();
        }
        after_lower = ch.is_lowercase();
        if part {
            word.extend(ch.to_lowercase());
        }
    }
    visit(word);
}

fn says_something(word: &str) -> bool {
    word.chars().nth(2).is_some() && STOP_WORDS.binary_search(&word).is_err()
}

/// Word stems of a task text (`MergeQueue` gives `merg`, `queu`).
fn terms(text: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    for_each_word(text, &mut String::new(), |word| {
        if says_something(word) {
            found.insert(stem(word).to_owned());
        }
    });
    found
}

/// Drops common English endings so `merging`, `merged` and `merges` meet `merge`.
fn stem(word: &str) -> &str {
    let mut stem = word;
    for ending in ["ing", "ed", "es", "s", "e"] {
        if let Some(rest) = stem.strip_suffix(ending)
            && rest.chars().nth(2).is_some()
        {
            stem = rest;
            break;
        }
    }
    stem.strip_suffix('e')
        .filter(|rest| rest.chars().nth(2).is_some())
        .unwrap_or(stem)
}

#[cfg(test)]
mod tests {
    use super::{STOP_WORDS, TaskTerms, rank, terms};
    use kas_domain::{Symbol, SymbolKind};

    fn symbol(path: &str, qualified: &str, kind: SymbolKind, doc: &str, rank: f64) -> Symbol {
        Symbol {
            name: qualified.to_owned(),
            qualified: qualified.to_owned(),
            kind,
            path: path.to_owned(),
            repo: None,
            line_start: 1,
            line_end: 1,
            signature: format!("fn {qualified}(value: u8)"),
            doc: (!doc.is_empty()).then(|| doc.to_owned()),
            body: String::new(),
            rank,
        }
    }

    fn mixed() -> Vec<Symbol> {
        use SymbolKind::{Component, Const, Function, Method, Module, Struct};
        let queue = "crates/merge/src/queue.rs";
        vec![
            symbol(queue, "MergeQueue::enqueue", Method, "Adds a branch.", 0.2),
            symbol(
                queue,
                "MergeQueue",
                Struct,
                "Branches waiting for review.",
                0.9,
            ),
            symbol(
                "crates/git/src/branch.rs",
                "merge_branch",
                Function,
                "",
                0.1,
            ),
            symbol("app/src/review.ts", "ReviewList", Component, "", 0.5),
            symbol(
                "app/src/api/client.ts",
                "createDaemonClient",
                Function,
                "",
                0.8,
            ),
            symbol("crates/merge/src/lib.rs", "merge::queue", Module, "", 0.7),
            symbol(
                "crates/merge/src/limits.rs",
                "MERGE_QUEUE_LIMIT",
                Const,
                "",
                0.7,
            ),
            symbol(
                "crates/merge/tests/queue.rs",
                "keeps_merged_branches",
                Function,
                "",
                0.6,
            ),
            symbol(queue, "tests::merges_branch_twice", Function, "", 0.4),
            symbol(
                "docs/helper.rs",
                "helper",
                Function,
                "Merges a branch.",
                0.3,
            ),
            symbol(
                "crates/a/review_queue.rs",
                "review_queue",
                Function,
                "",
                0.1,
            ),
            symbol(
                "crates/b/review_queue.rs",
                "review_queue",
                Function,
                "",
                0.9,
            ),
            // One rare title word is enough; stop words and camel case are split as for tasks.
            symbol("web/src/history.ts", "startRebase", Function, "", 0.2),
            symbol("web/src/menu.ts", "createMergeQueue", Function, "", 0.3),
            symbol("web/src/after.ts", "addTest", Function, "", 0.3),
        ]
    }

    #[test]
    fn mixed_set_keeps_its_order_and_scores() {
        let task = TaskTerms::from_texts(
            "Merging branches in the review queue after a rebase",
            ["The merge queue must not lose a branch after review."].into_iter(),
        );
        let area = ["crates/git".to_owned()];
        let order: Vec<String> = rank(mixed(), &task, &area)
            .iter()
            .map(|item| {
                format!(
                    "{:.6} {} {}",
                    item.score, item.symbol.path, item.symbol.qualified
                )
            })
            .collect();
        assert_eq!(
            order,
            [
                "3.350388 crates/git/src/branch.rs merge_branch",
                "3.086022 crates/merge/src/queue.rs MergeQueue",
                "2.772589 web/src/history.ts startRebase",
                "2.538974 crates/b/review_queue.rs review_queue",
                "2.538974 crates/a/review_queue.rs review_queue",
                "2.462764 crates/merge/src/queue.rs MergeQueue::enqueue",
                "1.961659 web/src/menu.ts createMergeQueue",
                "0.000000 app/src/api/client.ts createDaemonClient",
                "0.000000 app/src/review.ts ReviewList",
                "0.000000 docs/helper.rs helper",
                "0.000000 web/src/after.ts addTest",
                "3.214421 crates/merge/tests/queue.rs keeps_merged_branches",
                "3.214421 crates/merge/src/queue.rs tests::merges_branch_twice",
                "1.961659 crates/merge/src/lib.rs merge::queue",
                "1.961659 crates/merge/src/limits.rs MERGE_QUEUE_LIMIT",
            ]
        );
    }

    #[test]
    fn stop_words_are_sorted() {
        assert!(STOP_WORDS.is_sorted(), "binary_search needs the order");
    }

    #[test]
    fn identifiers_and_prose_share_stems() {
        let code = terms("src/services/MergeQueue.merge_branches");
        for word in ["merging", "queues", "branch", "service"] {
            assert!(terms(word).is_subset(&code), "{word}: {code:?}");
        }
    }

    #[test]
    fn filler_words_are_ignored() {
        assert!(terms("the one that must not be").is_empty());
    }
}
