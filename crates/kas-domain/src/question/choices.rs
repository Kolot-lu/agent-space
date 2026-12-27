//! Answer options of a question, and the user's answer built from them.

use super::validate::{ANSWER_MAX_CHARS, normalize_required};
use super::{AnswerSource, Question, QuestionAnswer};
use crate::DomainError;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Most options one question offers.
pub const QUESTION_MAX_OPTIONS: usize = 5;
const LABEL_MAX_CHARS: usize = 80;
const DESCRIPTION_MAX_CHARS: usize = 200;

/// One answer the asker proposes. Free text stays possible next to any option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionOption {
    /// Short name, unique within the question.
    pub label: String,
    /// What choosing it means.
    #[serde(default)]
    pub description: Option<String>,
    /// The asker would choose this one.
    #[serde(default)]
    pub recommended: bool,
}

/// Trims and checks a question's options.
///
/// # Errors
/// [`DomainError::Invalid`] for more than [`QUESTION_MAX_OPTIONS`] options, an empty or
/// over-long label or description, a repeated label, or two recommended options.
pub fn check_options(options: Vec<QuestionOption>) -> Result<Vec<QuestionOption>, DomainError> {
    let invalid = |reason| DomainError::Invalid {
        field: "options",
        reason,
    };
    if options.len() > QUESTION_MAX_OPTIONS {
        return Err(invalid("at most 5 options"));
    }
    if options.iter().filter(|option| option.recommended).count() > 1 {
        return Err(invalid("only one option can be recommended"));
    }
    let mut checked: Vec<QuestionOption> = Vec::with_capacity(options.len());
    for option in options {
        let label = normalize_required(option.label, "option label", LABEL_MAX_CHARS)?;
        if checked
            .iter()
            .any(|seen| seen.label.to_lowercase() == label.to_lowercase())
        {
            return Err(invalid("labels must differ"));
        }
        let description = option
            .description
            .filter(|text| !text.trim().is_empty())
            .map(|text| normalize_required(text, "option description", DESCRIPTION_MAX_CHARS))
            .transpose()?;
        checked.push(QuestionOption {
            label,
            description,
            recommended: option.recommended,
        });
    }
    Ok(checked)
}

impl Question {
    /// Offered answers, possibly none.
    #[must_use]
    pub fn options(&self) -> &[QuestionOption] {
        &self.options
    }

    /// Whether more than one option can be chosen.
    #[must_use]
    pub const fn multiple(&self) -> bool {
        self.multiple
    }

    /// Gives an open question its options. A question that already has some keeps them,
    /// so joining a question never changes what was asked.
    ///
    /// # Errors
    /// Invalid options (see [`check_options`]) or a closed question.
    pub fn offer(
        &mut self,
        options: Vec<QuestionOption>,
        multiple: bool,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        self.require_open("offer")?;
        let options = check_options(options)?;
        if self.options.is_empty() && !options.is_empty() {
            self.options = options;
            self.multiple = multiple;
            self.updated_at = at;
        }
        Ok(())
    }

    /// The user's answer: chosen option indices, own words, or both.
    ///
    /// # Errors
    /// [`DomainError::Invalid`] when both are empty, an index is unknown or repeated, more
    /// than one is chosen for a single-choice question, or the own text is over-long.
    pub fn user_answer(
        &self,
        chosen: Vec<u32>,
        own_text: &str,
        at: OffsetDateTime,
    ) -> Result<QuestionAnswer, DomainError> {
        let invalid = |reason| DomainError::Invalid {
            field: "answer",
            reason,
        };
        if chosen.len() > 1 && !self.multiple {
            return Err(invalid("choose one option"));
        }
        let mut labels = Vec::with_capacity(chosen.len());
        for (position, index) in chosen.iter().enumerate() {
            if chosen[..position].contains(index) {
                return Err(invalid("an option is chosen twice"));
            }
            let option = usize::try_from(*index)
                .ok()
                .and_then(|index| self.options.get(index))
                .ok_or_else(|| invalid("no such option"))?;
            labels.push(option.label.as_str());
        }
        let own = own_text.trim();
        if own.chars().count() > ANSWER_MAX_CHARS {
            return Err(invalid("too long"));
        }
        let text = match (labels.join(", "), own) {
            (picked, "") if picked.is_empty() => return Err(invalid("must not be empty")),
            (picked, "") => picked,
            (picked, own) if picked.is_empty() => own.to_owned(),
            (picked, own) => format!("{picked}; {own}"),
        };
        Ok(QuestionAnswer {
            text,
            source: AnswerSource::User,
            at,
            chosen,
            own_text: (!own.is_empty()).then(|| own.to_owned()),
        })
    }
}
