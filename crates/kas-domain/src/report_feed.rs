//! Project-feed lines.

use crate::{AgentId, DomainError, FeedEntryId, ProjectId, QuestionId, ReportId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const FEED_TEXT_MAX_CHARS: usize = 500;

/// One line in the project feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedKind {
    /// A report was created (text = one-line digest).
    Report {
        /// Report this feed line refers to.
        report: ReportId,
    },
    /// Coordinator status line.
    Status,
    /// Autonomy stopped, paused or resumed (text says why).
    Autonomy,
    /// A question was escalated to the user.
    Question {
        /// Question this feed line refers to.
        question: QuestionId,
    },
}

/// Stored project-feed line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedEntry {
    id: FeedEntryId,
    project: ProjectId,
    at: OffsetDateTime,
    kind: FeedKind,
    author: Option<AgentId>,
    text: String,
}

impl FeedEntry {
    /// Creates a feed entry after validating the text length.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `text` is empty or longer than 500 characters.
    pub fn new(
        id: FeedEntryId,
        project: ProjectId,
        at: OffsetDateTime,
        kind: FeedKind,
        author: Option<AgentId>,
        text: &str,
    ) -> Result<Self, DomainError> {
        let text = validate_feed_text(text)?;
        Ok(Self {
            id,
            project,
            at,
            kind,
            author,
            text,
        })
    }

    /// Feed entry identifier.
    #[must_use]
    pub const fn id(&self) -> FeedEntryId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// When the entry was appended.
    #[must_use]
    pub const fn at(&self) -> OffsetDateTime {
        self.at
    }

    /// Kind of feed line.
    #[must_use]
    pub const fn kind(&self) -> &FeedKind {
        &self.kind
    }

    /// Author agent, if any.
    #[must_use]
    pub const fn author(&self) -> Option<AgentId> {
        self.author
    }

    /// One-line feed text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Maps the feed text through `f`. Ids and timestamps stay unchanged.
    #[must_use]
    pub fn map_text(mut self, f: impl FnOnce(String) -> String) -> Self {
        self.text = f(self.text);
        self
    }
}

fn validate_feed_text(text: &str) -> Result<String, DomainError> {
    let text = text.trim().to_owned();
    let len = text.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "text",
            reason: "must not be empty",
        });
    }
    if len > FEED_TEXT_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "text",
            reason: "must be at most 500 characters",
        });
    }
    Ok(text)
}
