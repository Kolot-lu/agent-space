//! Arguments of the tools that ask the user and leave a question.

use kas_domain::QuestionOption;
use schemars::JsonSchema;
use serde::Deserialize;

/// One proposed answer.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct OptionArgs {
    /// Short name, at most 80 characters.
    pub label: String,
    /// What choosing it means, at most 200 characters.
    #[serde(default)]
    pub description: Option<String>,
    /// The one you would choose; at most one.
    #[serde(default)]
    pub recommended: bool,
}

impl From<OptionArgs> for QuestionOption {
    fn from(option: OptionArgs) -> Self {
        Self {
            label: option.label,
            description: option.description,
            recommended: option.recommended,
        }
    }
}

/// One question of an `ask_user` call.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UserQuestionArgs {
    /// The question, readable on its own.
    pub text: String,
    /// What the user needs to know to decide.
    #[serde(default)]
    pub context: Option<String>,
    /// Up to 5 proposed answers. The user can always write their own.
    #[serde(default)]
    pub options: Vec<OptionArgs>,
    /// Whether several options can be chosen.
    #[serde(default)]
    pub multiple: bool,
    /// Ask even if the user answered this text lately. Set it when you need an approval.
    #[serde(default)]
    pub ask_again: bool,
}

/// `ask_user` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AskUserArgs {
    /// 1 to 4 questions.
    pub questions: Vec<UserQuestionArgs>,
}

/// `withdraw_question` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct WithdrawQuestionArgs {
    /// Question you no longer wait for.
    pub id: String,
    /// Open question to wait for instead, because it asks the same.
    #[serde(default)]
    pub join: Option<String>,
}
