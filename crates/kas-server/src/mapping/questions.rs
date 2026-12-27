//! Domain question ↔ wire DTO mapping.

use super::time::unix_millis;
use kas_app::SaveAs;
use kas_domain::{
    self as domain, AnswerSource, Question, QuestionAnswer, QuestionOption, QuestionStatus,
};
use kas_protocol::{
    self as wire, AnswerSourceDto, ApiError, ErrorCode, QuestionAnswerDto, QuestionDto,
    QuestionOptionDto, QuestionStatusDto, SaveAsDto,
};

/// Maps a domain question onto the wire DTO.
#[must_use]
pub(crate) fn question(question: &Question) -> QuestionDto {
    QuestionDto {
        id: wire::QuestionId::new(question.id().to_string()),
        project: wire::ProjectId::new(question.project().to_string()),
        task: question.task().map(|id| wire::TaskId::new(id.to_string())),
        asker: wire::AgentId::new(question.asker().to_string()),
        text: question.text().to_owned(),
        context: question.context().map(ToOwned::to_owned),
        blocking: question.blocking(),
        status: status_out(question.status()),
        answer: question.stored_answer().map(answer_out),
        inbox_message: question
            .inbox_message()
            .map(|id| wire::MessageId::new(id.to_string())),
        escalate_note: question.escalate_note().map(ToOwned::to_owned),
        created_at: unix_millis(question.created_at()),
        updated_at: unix_millis(question.updated_at()),
        answered_at: question.answered_at().map(unix_millis),
        escalated_at: question.escalated_at().map(unix_millis),
        options: (!question.options().is_empty())
            .then(|| question.options().iter().map(option_out).collect()),
        multiple: question.multiple().then_some(true),
        group: question
            .user_place()
            .map(|(group, _)| wire::QuestionGroupId::new(group.to_string())),
        position: question.user_place().map(|(_, position)| position),
        waiting: Some(
            question
                .asks()
                .into_iter()
                .map(|ask| wire::AgentId::new(ask.agent.to_string()))
                .collect(),
        ),
    }
}

fn option_out(option: &QuestionOption) -> QuestionOptionDto {
    QuestionOptionDto {
        label: option.label.clone(),
        description: option.description.clone(),
        recommended: option.recommended,
    }
}

/// Parses a wire question id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_question_id(id: &wire::QuestionId) -> Result<domain::QuestionId, ApiError> {
    id.as_str().parse().map_err(|_| ApiError {
        code: ErrorCode::BadRequest,
        message: format!("invalid question id `{}`", id.as_str()),
    })
}

/// Maps a wire save-as choice onto the application enum.
#[must_use]
pub(crate) fn save_as_in(save_as: SaveAsDto) -> SaveAs {
    match save_as {
        SaveAsDto::Fact => SaveAs::Fact,
        SaveAsDto::Decision => SaveAs::Decision,
        SaveAsDto::Rule => SaveAs::Rule,
    }
}

fn status_out(status: QuestionStatus) -> QuestionStatusDto {
    match status {
        QuestionStatus::Open => QuestionStatusDto::Open,
        QuestionStatus::Escalated => QuestionStatusDto::Escalated,
        QuestionStatus::Answered => QuestionStatusDto::Answered,
        QuestionStatus::Expired => QuestionStatusDto::Expired,
        QuestionStatus::Cancelled => QuestionStatusDto::Cancelled,
    }
}

fn answer_out(answer: &QuestionAnswer) -> QuestionAnswerDto {
    QuestionAnswerDto {
        text: answer.text().to_owned(),
        chosen: (!answer.chosen().is_empty()).then(|| answer.chosen().to_vec()),
        own_text: answer.own_text().map(ToOwned::to_owned),
        source: source_out(answer.source()),
        at: unix_millis(answer.at()),
    }
}

fn source_out(source: &AnswerSource) -> AnswerSourceDto {
    match source {
        AnswerSource::Coordinator => AnswerSourceDto::Coordinator,
        AnswerSource::Memory { record } => AnswerSourceDto::Memory {
            record: wire::MemoryRecordId::new(record.to_string()),
        },
        AnswerSource::Agent { id } => AnswerSourceDto::Agent {
            id: wire::AgentId::new(id.to_string()),
        },
        AnswerSource::User => AnswerSourceDto::User,
        AnswerSource::Previous { question } => AnswerSourceDto::Previous {
            question: wire::QuestionId::new(question.to_string()),
        },
    }
}
