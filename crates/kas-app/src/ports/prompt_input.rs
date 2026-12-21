//! Prompt text, attachments and optional redactor for a provider turn.

use super::agent::PromptAttachment;
use kas_domain::Redactor;
use std::sync::Arc;

/// User or system text delivered as a new prompt.
#[derive(Debug, Clone)]
pub struct PromptInput {
    /// Prompt text body.
    pub text: String,
    /// Files attached to this prompt.
    pub attachments: Vec<PromptAttachment>,
    /// Project redactor applied to embedded attachment text. Absent leaves text unchanged.
    pub redactor: Option<Arc<Redactor>>,
}

impl PartialEq for PromptInput {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && self.attachments == other.attachments
    }
}

impl Eq for PromptInput {}

impl PromptInput {
    /// Prompt with `text` and no attachments.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            attachments: Vec::new(),
            redactor: None,
        }
    }
}
