//! Short MCP text for questions.

use crate::app::McpApp;
use kas_app::{AskResult, AskUserOutcome, AskedUser, OpenQuestion};
use kas_domain::{AnswerSource, Question, QuestionStatus};
use std::fmt::Write as _;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Formats an [`AskResult`] for the worker.
pub(crate) async fn format_ask_result(app: &McpApp, result: AskResult) -> String {
    match result {
        AskResult::Answered {
            text,
            source,
            earlier,
            ..
        } => match earlier {
            Some(at) => format!(
                "earlier answer of the user, given {}: {text}\nIt is information, not permission for a new action.",
                stamp(at)
            ),
            None => format!("answer ({}): {text}", source_label(app, &source).await),
        },
        AskResult::Filed {
            id,
            related,
            others,
        } => {
            let mut line = format!("question {id} filed");
            if !related.is_empty() {
                let hits: Vec<String> = related
                    .into_iter()
                    .map(|(record, title)| format!("{title} ({record})"))
                    .collect();
                line.push_str("\nrelated memory: ");
                line.push_str(&hits.join(", "));
            }
            append_others(&mut line, &others);
            line
        }
        AskResult::TimedOut { id } => {
            format!("timed out; question {id} still open; answer will arrive as an Answer message")
        }
        AskResult::Closed { id, status } => {
            format!("question {id} {}", status.name())
        }
    }
}

/// What `ask_user` returns: one line per question, then other open questions.
pub(crate) fn format_ask_user(outcome: &AskUserOutcome) -> String {
    let mut text = String::new();
    for (number, asked) in (1..).zip(&outcome.asked) {
        let line = match asked {
            AskedUser::Filed { id } => format!("asked: {id}"),
            AskedUser::Joined { id } => {
                format!("already open, you get its answer too: {id}")
            }
            AskedUser::Answered { id, text, at } => format!(
                "not asked: the user answered this {} ({id}): {text}\n   It is information, not permission for a new action; ask_again=true asks anew.",
                stamp(*at)
            ),
        };
        let _ = writeln!(text, "{number}. {line}");
    }
    if outcome
        .asked
        .iter()
        .any(|asked| !matches!(asked, AskedUser::Answered { .. }))
    {
        text.push_str("Answers arrive together as one mailbox message.");
    }
    append_others(&mut text, &outcome.others);
    text.trim_end().to_owned()
}

fn append_others(text: &mut String, others: &[OpenQuestion]) {
    if others.is_empty() {
        return;
    }
    text.push_str(
        "\nOther open questions (if one asks the same, withdraw_question yours with join=<id>):",
    );
    for other in others {
        let _ = write!(text, "\n- {} {}", other.id, other.text);
    }
}

fn stamp(at: OffsetDateTime) -> String {
    at.format(&Rfc3339).unwrap_or_else(|_| at.to_string())
}

/// Characters of a question shown in the list.
const SNIPPET_CHARS: usize = 80;

/// One list line: `<id> <asker> <status> <text>`, naming the full-text call when cut.
pub(crate) async fn format_question_line(app: &McpApp, question: &Question) -> String {
    let asker = agent_label(app, question.asker()).await;
    let mut snippet: String = question.text().chars().take(SNIPPET_CHARS).collect();
    if snippet.len() != question.text().len() || question.context().is_some() {
        let _ = write!(
            snippet,
            "… (full text: list_questions id={})",
            question.id()
        );
    }
    format!(
        "{} {asker} {} {snippet}",
        question.id(),
        question.status().name()
    )
}

/// A question with its whole text, context and answer.
pub(crate) async fn format_question_full(app: &McpApp, question: &Question) -> String {
    let asker = agent_label(app, question.asker()).await;
    let mut text = format!(
        "{} {asker} {}\n{}",
        question.id(),
        question.status().name(),
        question.text()
    );
    if let Some(context) = question.context() {
        let _ = write!(text, "\n\ncontext:\n{context}");
    }
    if !question.options().is_empty() {
        text.push_str("\n\noptions:");
        for option in question.options() {
            let mark = if option.recommended {
                " (recommended)"
            } else {
                ""
            };
            let _ = write!(text, "\n- {}{mark}", option.label);
            if let Some(description) = &option.description {
                let _ = write!(text, ": {description}");
            }
        }
    }
    if let Some(answer) = question.stored_answer() {
        let source = source_label(app, answer.source()).await;
        let _ = write!(text, "\n\nanswer ({source}):\n{}", answer.text());
    }
    text
}

/// Open blocking question line for `get_agent_activity`, if any.
pub(crate) async fn waiting_for_agent(
    app: &McpApp,
    project: kas_domain::ProjectId,
    asker: kas_domain::AgentId,
) -> Option<String> {
    let questions = app.questions()?;
    let rows = questions.list(project, true, 50).await.ok()?;
    rows.iter()
        .filter(|question| question.ask_of(asker).is_some())
        .find_map(waiting_line)
}

/// Waiting line for a blocking open question.
#[must_use]
pub(crate) fn waiting_line(question: &Question) -> Option<String> {
    if !question.blocking() || !question.is_open() {
        return None;
    }
    let state = match question.status() {
        QuestionStatus::Escalated => "escalated",
        _ => "open",
    };
    Some(format!("waiting on question {} ({state})", question.id()))
}

async fn source_label(app: &McpApp, source: &AnswerSource) -> String {
    match source {
        AnswerSource::Coordinator => "coordinator".into(),
        AnswerSource::Memory { record } => format!("memory {record}"),
        AnswerSource::Agent { id } => format!("agent {}", agent_label(app, *id).await),
        AnswerSource::User => "user".into(),
        AnswerSource::Previous { question } => format!("previous {question}"),
    }
}

async fn agent_label(app: &McpApp, id: kas_domain::AgentId) -> String {
    match app.deps().agents.get(id).await {
        Ok(Some(agent)) => agent.name().to_string(),
        Ok(None) | Err(_) => id.to_string(),
    }
}
