//! Whether a summarizer reply talks to a person instead of describing code.

/// Words of a reply to somebody. Stored summaries are read by agents as facts about the code.
const PERSON_WORDS: &[&str] = &[
    "me", "my", "you", "you'd", "you'll", "you're", "you've", "your", "yours",
];

/// True when the text speaks as "I" or to "you". Quoted code and strings do not count.
pub(in crate::services::memory) fn addresses_a_person(text: &str) -> bool {
    text.split('`')
        .step_by(2)
        .flat_map(|outside_code| outside_code.split('"').step_by(2))
        .any(speaks_to_somebody)
}

fn speaks_to_somebody(text: &str) -> bool {
    let text = text.replace('’', "'");
    // `/`, `-` and `_` stay inside a word, so `I/O` and `my_field` are not pronouns.
    text.split(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '\'' | '/' | '-' | '_')))
        .map(|word| word.trim_matches('\''))
        .any(|word| {
            word == "I"
                || word.starts_with("I'")
                || PERSON_WORDS.contains(&word.to_lowercase().as_str())
        })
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
        ] {
            assert!(!addresses_a_person(text), "{text}");
        }
    }
}
