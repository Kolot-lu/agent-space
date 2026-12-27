//! Which symbols have something to do with a task: its words, then the areas its role works in.

use kas_domain::{Symbol, SymbolKind, Task};
use std::collections::{HashMap, HashSet};

/// Words that say nothing about which code a task touches.
const STOP_WORDS: &str = "a about add after again all also an and any are as at be been before \
    but by can cannot does done each fix for from had has have how if in into is it its make \
    more must new no not now of on one only or other our out over project seen should show \
    so some test tests than that the their them then there these they this those to too two \
    up use used very want wanted was we were what when where which while who why will with \
    without would you";
/// A match in the signature or doc counts for less than one in the path or name.
const WEAK_WEIGHT: f64 = 0.4;
/// Lift for code in a folder the task's role has worked in before.
const ROLE_BOOST: f64 = 1.5;
/// Matches scoring below this share of the best one are noise.
const CUTOFF: f64 = 0.4;

/// Stemmed words of a task.
pub(super) struct TaskTerms {
    title: HashSet<String>,
    all: HashSet<String>,
}

impl TaskTerms {
    pub(super) fn of(task: &Task) -> Self {
        let spec = task.spec();
        let title = terms(task.title().as_str());
        let mut all = title.clone();
        for text in std::iter::once(&spec.description)
            .chain(&spec.steps)
            .chain(&spec.acceptance)
        {
            all.extend(terms(text));
        }
        Self { title, all }
    }
}

/// A symbol and how much it has to do with the task; zero means nothing.
pub(super) struct Scored {
    pub(super) symbol: Symbol,
    pub(super) score: f64,
    /// A `mod` line, a constant or test code: listed only after real code.
    pub(super) filler: bool,
}

/// Words of one symbol: `strong` from path and name, `weak` from signature and doc.
struct Words {
    strong: HashSet<String>,
    weak: HashSet<String>,
}

/// Scores every symbol: real code first, best first; equal scores keep the code-map rank.
///
/// Unrelated symbols score zero. `role_area` lists folders the task's role works in.
pub(super) fn rank(symbols: Vec<Symbol>, task: &TaskTerms, role_area: &[String]) -> Vec<Scored> {
    let words: Vec<Words> = symbols.iter().map(words_of).collect();
    let counts = document_counts(&words, &task.all);
    let total = symbols.len();
    let mut scored: Vec<Scored> = symbols
        .into_iter()
        .zip(words)
        .map(|(symbol, words)| {
            let mut score = text_score(&words, task, &counts, total);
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
fn text_score(words: &Words, task: &TaskTerms, counts: &HashMap<&str, usize>, total: usize) -> f64 {
    let rare = (total / 20).max(3);
    let (mut score, mut strong, mut matched, mut title_hit) = (0.0, 0_u32, 0_u32, false);
    for term in &task.all {
        let weight = if words.strong.contains(term) {
            strong += 1;
            1.0
        } else if words.weak.contains(term) {
            WEAK_WEIGHT
        } else {
            continue;
        };
        matched += 1;
        let count = counts.get(term.as_str()).copied().unwrap_or(1).max(1);
        title_hit |= weight >= 1.0 && task.title.contains(term) && count <= rare;
        score += weight * (1.0 + ratio(total, count)).ln();
    }
    if title_hit || (strong > 0 && matched > 1) {
        score
    } else {
        0.0
    }
}

fn ratio(total: usize, count: usize) -> f64 {
    let narrow = |value: usize| f64::from(u32::try_from(value).unwrap_or(u32::MAX));
    narrow(total) / narrow(count)
}

/// Number of symbols that contain each task term.
fn document_counts<'a>(words: &[Words], terms: &'a HashSet<String>) -> HashMap<&'a str, usize> {
    terms
        .iter()
        .map(|term| {
            let count = words
                .iter()
                .filter(|item| item.strong.contains(term) || item.weak.contains(term))
                .count();
            (term.as_str(), count)
        })
        .collect()
}

fn words_of(symbol: &Symbol) -> Words {
    let mut strong = terms(&symbol.path);
    strong.extend(terms(&symbol.qualified));
    let mut weak = terms(&symbol.signature);
    if let Some(doc) = &symbol.doc {
        weak.extend(terms(doc));
    }
    Words { strong, weak }
}

/// Lowercase word stems of prose, paths and identifiers (`MergeQueue` gives `merg`, `queu`).
fn terms(text: &str) -> HashSet<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut after_lower = false;
    for ch in text.chars() {
        if !ch.is_alphanumeric() || (after_lower && ch.is_uppercase()) {
            words.push(std::mem::take(&mut word));
        }
        after_lower = ch.is_lowercase();
        if ch.is_alphanumeric() {
            word.extend(ch.to_lowercase());
        }
    }
    words.push(word);
    words
        .iter()
        .filter(|word| {
            word.chars().count() > 2 && !STOP_WORDS.split_whitespace().any(|stop| stop == *word)
        })
        .map(|word| stem(word))
        .collect()
}

/// Drops common English endings so `merging`, `merged` and `merges` meet `merge`.
fn stem(word: &str) -> String {
    let mut stem = word;
    for ending in ["ing", "ed", "es", "s", "e"] {
        if let Some(rest) = stem.strip_suffix(ending)
            && rest.chars().count() > 2
        {
            stem = rest;
            break;
        }
    }
    stem.strip_suffix('e')
        .filter(|rest| rest.chars().count() > 2)
        .unwrap_or(stem)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::terms;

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
