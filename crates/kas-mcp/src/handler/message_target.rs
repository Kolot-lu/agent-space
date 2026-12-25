//! `send_message` `target`: parse the string form and check the id belongs to the project.

use crate::app::McpApp;
use crate::format::bad_args;
use kas_app::{AppError, AppResult, ProjectScope};
use kas_domain::{ChangesetId, MemoryRecordId, MessagePage, MessageTarget, ProjectId, QuestionId};
use rmcp::ErrorData as McpError;
use std::str::FromStr;

/// Accepted forms, listed in parse errors.
pub(crate) const TARGET_FORMS: &str =
    "changeset:<id>, rule:<id>, rule_proposals, question:<id>, page:secrets, page:repositories";

/// Parses `changeset:<id>`, `rule:<id>`, `rule_proposals`, `question:<id>` or `page:<name>`.
pub(crate) fn parse_message_target(raw: &str) -> Result<MessageTarget, McpError> {
    let raw = raw.trim();
    let invalid = || bad_args(format!("invalid target `{raw}`; use {TARGET_FORMS}"));
    if raw == "rule_proposals" {
        return Ok(MessageTarget::RuleProposals);
    }
    let (kind, value) = raw.split_once(':').ok_or_else(invalid)?;
    let value = value.trim();
    match kind.trim() {
        "changeset" => ChangesetId::from_str(value)
            .map(|id| MessageTarget::Changeset { id })
            .map_err(|_| invalid()),
        "rule" => MemoryRecordId::from_str(value)
            .map(|id| MessageTarget::Rule { id })
            .map_err(|_| invalid()),
        "question" => QuestionId::from_str(value)
            .map(|id| MessageTarget::Question { id })
            .map_err(|_| invalid()),
        "page" => match value {
            "secrets" => Ok(MessageTarget::Page {
                page: MessagePage::Secrets,
            }),
            "repositories" => Ok(MessageTarget::Page {
                page: MessagePage::Repositories,
            }),
            _ => Err(invalid()),
        },
        _ => Err(invalid()),
    }
}

/// Fails with `NotFound` when the target's id is missing or owned by another project.
pub(crate) async fn check_target_in_project(
    app: &McpApp,
    project: ProjectId,
    target: MessageTarget,
) -> AppResult<()> {
    let unavailable = |what: &str| AppError::Validation(format!("{what} are not available"));
    match target {
        MessageTarget::Changeset { id } => {
            let service = app.changesets().ok_or_else(|| unavailable("changesets"))?;
            service.get(project, id).await.map(|_| ())
        }
        MessageTarget::Rule { id } => {
            let service = app.rules().ok_or_else(|| unavailable("rules"))?;
            service.get(project, id).await.map(|_| ())
        }
        MessageTarget::Question { id } => {
            let service = app.questions().ok_or_else(|| unavailable("questions"))?;
            service
                .get(ProjectScope::Project(project), id)
                .await
                .map(|_| ())
        }
        MessageTarget::RuleProposals | MessageTarget::Page { .. } => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_form() {
        let id = "00000000-0000-0000-0000-000000000001";
        assert!(matches!(
            parse_message_target(&format!("changeset:{id}")),
            Ok(MessageTarget::Changeset { .. })
        ));
        assert!(matches!(
            parse_message_target(&format!(" rule: {id} ")),
            Ok(MessageTarget::Rule { .. })
        ));
        assert!(matches!(
            parse_message_target(&format!("question:{id}")),
            Ok(MessageTarget::Question { .. })
        ));
        assert_eq!(
            parse_message_target("rule_proposals").ok(),
            Some(MessageTarget::RuleProposals)
        );
        assert_eq!(
            parse_message_target("page:secrets").ok(),
            Some(MessageTarget::Page {
                page: MessagePage::Secrets
            })
        );
    }

    #[test]
    fn rejects_unknown_forms() {
        for raw in ["", "changeset", "changeset:nope", "page:tasks", "task:1"] {
            assert!(parse_message_target(raw).is_err(), "{raw}");
        }
    }
}
