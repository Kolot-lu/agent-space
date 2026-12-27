//! Whether a summarizer reply talks to a person instead of describing code.

/// Words of a reply to somebody. Stored summaries are read by agents as facts about the code.
const PERSON_WORDS: &[&str] = &[
    "me", "my", "you", "you'd", "you'll", "you're", "you've", "your", "yours",
];
/// Verbs after which "you" still describes what code does: "lets you filter".
const DESCRIBING_VERBS: &[&str] = &["lets", "helps", "gives"];

/// True when the text speaks as "I" or to "you". Quoted code and strings do not count.
pub(in crate::services::memory) fn addresses_a_person(text: &str) -> bool {
    text.split('`')
        .step_by(2)
        .flat_map(|outside_code| outside_code.split('"').step_by(2))
        .flat_map(|outside_quotes| outside_quotes.split(['.', ',', ';', ':', '!', '?', '\n']))
        .any(speaks_to_somebody)
}

fn speaks_to_somebody(clause: &str) -> bool {
    let clause = clause.replace('’', "'");
    // `/`, `-` and `_` stay inside a word, so `I/O` and `my_field` are not pronouns.
    let words: Vec<&str> = clause
        .split(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '\'' | '/' | '-' | '_')))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().enumerate().any(|(at, word)| {
        if *word == "I" || word.starts_with("I'") {
            return true;
        }
        let word = word.to_lowercase();
        PERSON_WORDS.contains(&word.as_str()) && !(word == "you" && describes_code(&words, at))
    })
}

/// "lets you", "helps you", "gives you" and "allows you to".
fn describes_code(words: &[&str], at: usize) -> bool {
    let Some(before) = at.checked_sub(1).and_then(|index| words.get(index)) else {
        return false;
    };
    let before = before.to_lowercase();
    DESCRIBING_VERBS.contains(&before.as_str())
        || (before == "allows"
            && words
                .get(at + 1)
                .is_some_and(|next| next.eq_ignore_ascii_case("to")))
}

#[cfg(test)]
mod tests {
    use super::addresses_a_person;

    #[test]
    fn chat_replies_are_recognized() {
        for text in [
            "The symbol list you pasted covers the whole workspace.",
            "I haven't opened the code.",
            "Name it and I’ll read its code.",
            "Let me know which module is meant.",
            "If you meant one specific module, name it.",
            "It lets you see what you pasted.",
            "The screen lets you filter your tasks.",
            "Ask what it allows. You decide.",
        ] {
            assert!(addresses_a_person(text), "{text}");
        }
    }

    #[test]
    fn descriptions_of_code_are_not() {
        for text in [
            "A Rust workspace with a desktop app that coordinates coding agents.",
            "Handles file I/O and the my_field column.",
            "The `you` variable holds the caller.",
            "Shows the \"Are you sure\" dialog before deleting.",
            "The board lets you filter tasks.",
            "Lets you pick a model.",
            "The form allows you to add a repository.",
            "The timeline helps you follow a run and gives you the cost.",
        ] {
            assert!(!addresses_a_person(text), "{text}");
        }
    }
}
