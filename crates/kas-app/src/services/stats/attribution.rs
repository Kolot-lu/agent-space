//! Attribution of a Done task to one (provider, model, role) and related counts.

use super::active::active_time;
use crate::ports::TaskModelTokens;
use crate::services::review::parse_send_back_body;
use kas_domain::{AgentEvent, Message, Task, TaskSample, size_bucket};
use time::OffsetDateTime;

/// Dominant (provider, model, role): most tokens, ties broken by the latest row.
#[must_use]
pub(crate) fn dominant(rows: &[TaskModelTokens]) -> Option<&TaskModelTokens> {
    rows.iter().max_by(|left, right| {
        left.tokens
            .cmp(&right.tokens)
            .then(left.last_at.cmp(&right.last_at))
    })
}

/// Tokens billed on the task across every model.
#[must_use]
pub(crate) fn task_tokens(rows: &[TaskModelTokens]) -> u64 {
    rows.iter()
        .map(|row| row.tokens)
        .fold(0_u64, u64::saturating_add)
}

/// Send-back notes whose parsed title matches the task.
#[must_use]
pub(crate) fn send_back_count(task: &Task, messages: &[Message]) -> u32 {
    let title = task.title().as_str();
    let count = messages
        .iter()
        .filter(|message| message.project_id() == task.project_id())
        .filter(|message| {
            parse_send_back_body(message.body()).is_some_and(|(found, _)| found == title)
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Builds one attributed sample. `rows` must be the ledger groups of this task.
#[must_use]
pub(crate) fn sample_of(
    task: &Task,
    rows: &[TaskModelTokens],
    messages: &[Message],
    events: &[AgentEvent],
) -> Option<TaskSample> {
    let winner = dominant(rows)?;
    let (active, active_estimated) = task_active(task, events);
    Some(TaskSample {
        provider: winner.provider.clone(),
        model: winner.model.clone(),
        role: winner.role.clone(),
        send_backs: send_back_count(task, messages),
        active,
        active_estimated,
        size: size_bucket(task.estimate()),
        tokens: task_tokens(rows),
    })
}

fn task_active(task: &Task, events: &[AgentEvent]) -> (std::time::Duration, bool) {
    match (task.started_at(), task.finished_at()) {
        (Some(started), Some(finished)) => active_time(events, started, finished),
        _ => (std::time::Duration::ZERO, true),
    }
}

/// Whether `finished_at` falls in `[since, now]`.
#[must_use]
pub(crate) fn in_window(finished: Option<OffsetDateTime>, since: OffsetDateTime) -> bool {
    finished.is_some_and(|at| at >= since)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use kas_domain::{
        AgentEventKind, AgentId, MessageId, MessageKind, ProjectId, ProviderId, Recipient,
        RoleName, Sender, StopReason, TaskId, TaskSpec, TaskTitle,
    };
    use time::Duration;
    use uuid::Uuid;

    fn tokens_row(model: &str, tokens: u64, hour: i64) -> TaskModelTokens {
        TaskModelTokens {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
            provider: ProviderId::new("claude").expect("provider"),
            model: model.into(),
            role: RoleName::new("core").expect("role"),
            tokens,
            last_at: OffsetDateTime::UNIX_EPOCH + Duration::hours(hour),
        }
    }

    #[test]
    fn dominant_model_uses_tokens_then_latest_row() {
        let rows = vec![tokens_row("opus", 10, 1), tokens_row("sonnet", 10, 2)];
        assert_eq!(
            dominant(&rows).map(|row| row.model.as_str()),
            Some("sonnet")
        );
        let more = vec![tokens_row("opus", 11, 1), tokens_row("sonnet", 10, 9)];
        assert_eq!(dominant(&more).map(|row| row.model.as_str()), Some("opus"));
        assert!(dominant(&[]).is_none());
    }

    #[test]
    fn send_backs_count_matching_titles() {
        let project = ProjectId::from_uuid(Uuid::from_u128(2));
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(3)),
            project,
            TaskTitle::new("Ship").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        );
        let note = Message::new(
            MessageId::from_uuid(Uuid::from_u128(4)),
            project,
            Sender::User,
            Recipient::Broadcast,
            MessageKind::Note,
            "back".into(),
            "Changes requested on \"Ship\": fix it".into(),
            None,
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("message");
        let other = Message::new(
            MessageId::from_uuid(Uuid::from_u128(5)),
            project,
            Sender::User,
            Recipient::Broadcast,
            MessageKind::Note,
            "other".into(),
            "Changes requested on \"Other\": no".into(),
            None,
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("message");
        assert_eq!(send_back_count(&task, &[note, other]), 1);
    }

    fn event(seq: u64, at: OffsetDateTime, kind: AgentEventKind) -> AgentEvent {
        AgentEvent {
            agent_id: AgentId::from_uuid(Uuid::from_u128(9)),
            seq,
            at,
            kind,
        }
    }

    #[test]
    fn active_time_clips_turns_and_fallback_marks_estimated() {
        let start = OffsetDateTime::UNIX_EPOCH + Duration::hours(1);
        let finish = start + Duration::hours(2);
        let events = vec![
            event(1, start - Duration::minutes(10), AgentEventKind::Started),
            event(
                2,
                start + Duration::minutes(30),
                AgentEventKind::TurnFinished {
                    stop_reason: StopReason::EndTurn,
                },
            ),
        ];
        let (active, estimated) = super::super::active::active_time(&events, start, finish);
        assert!(!estimated);
        assert_eq!(active, std::time::Duration::from_mins(30));
        let (fallback, estimated) = super::super::active::active_time(&[], start, finish);
        assert!(estimated);
        assert_eq!(fallback, std::time::Duration::from_hours(2));
    }
}
