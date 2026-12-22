//! Merge-queue DTOs.

use kas_domain::{self as domain, MergeCheck, MergeEntry, MergeFailure, MergeStep};
use kas_protocol::{
    self as wire, CommandId, MergeCheckDto, MergeEntryDto, MergeFailureDto, MergeStepDto,
};

use super::time::unix_millis;

/// Maps a domain merge-queue entry to the wire DTO.
#[must_use]
pub(crate) fn merge_entry(entry: &MergeEntry) -> MergeEntryDto {
    MergeEntryDto {
        id: wire::MergeEntryId::new(entry.id().to_string()),
        project: wire::ProjectId::new(entry.project().to_string()),
        task: wire::TaskId::new(entry.task().to_string()),
        repo: wire::RepoId::new(entry.repo().to_string()),
        repo_name: entry.repo_name().to_owned(),
        branch: entry.branch().to_owned(),
        target: entry.target().to_owned(),
        step: merge_step(entry.step()),
        attempts: entry.attempts(),
        queued_at: unix_millis(entry.queued_at()),
        updated_at: unix_millis(entry.updated_at()),
    }
}

/// Maps a wire merge check into the domain type.
///
/// # Errors
/// Returns a domain error when name or argv fail validation.
pub(crate) fn merge_check_in(check: &MergeCheckDto) -> Result<MergeCheck, domain::DomainError> {
    MergeCheck::new(check.name.clone(), check.argv.clone())
}

fn merge_step(step: &MergeStep) -> MergeStepDto {
    match step {
        MergeStep::Queued => MergeStepDto::Queued,
        MergeStep::Updating => MergeStepDto::Updating,
        MergeStep::Checking { done, total, run } => MergeStepDto::Checking {
            done: *done,
            total: *total,
            run: run.map(|id| CommandId::new(id.to_string())),
        },
        MergeStep::Advancing => MergeStepDto::Advancing,
        MergeStep::Merged { commit } => MergeStepDto::Merged {
            commit: commit.clone(),
        },
        MergeStep::SentBack { reason } => MergeStepDto::SentBack {
            reason: merge_failure(reason),
        },
        MergeStep::Blocked { reason } => MergeStepDto::Blocked {
            reason: merge_failure(reason),
        },
        MergeStep::Cancelled => MergeStepDto::Cancelled,
    }
}

fn merge_failure(reason: &MergeFailure) -> MergeFailureDto {
    match reason {
        MergeFailure::Conflicts { files } => MergeFailureDto::Conflicts {
            files: files.clone(),
        },
        MergeFailure::CheckFailed { check, run } => MergeFailureDto::CheckFailed {
            check: check.clone(),
            run: CommandId::new(run.to_string()),
        },
        MergeFailure::TargetDirty { files } => MergeFailureDto::TargetDirty {
            files: files.clone(),
        },
        MergeFailure::TargetMoving => MergeFailureDto::TargetMoving,
        MergeFailure::Error { message } => MergeFailureDto::Error {
            message: message.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use super::merge_entry;
    use kas_app::AppEvent;
    use kas_protocol::Event;
    use time::OffsetDateTime;
    use uuid::Uuid;

    #[test]
    fn merge_entry_and_event_map_to_wire() {
        let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
        let entry = kas_domain::MergeEntry::new(kas_domain::NewMergeEntry {
            id: kas_domain::MergeEntryId::from_uuid(Uuid::from_u128(1)),
            project,
            task: kas_domain::TaskId::from_uuid(Uuid::from_u128(3)),
            repo: kas_domain::RepoId::from_uuid(Uuid::from_u128(4)),
            repo_name: "app".into(),
            branch: "kas/p/w".into(),
            target: "main".into(),
            now: OffsetDateTime::UNIX_EPOCH,
        })
        .expect("entry");
        let dto = merge_entry(&entry);
        assert_eq!(dto.id.as_str(), entry.id().to_string());
        let wire = super::super::event::event(AppEvent::MergeQueueChanged {
            project,
            entry: entry.clone(),
        })
        .expect("wire event");
        match wire {
            Event::MergeQueueChanged {
                project: got,
                entry: mapped_entry,
            } => {
                assert_eq!(got.as_str(), project.to_string());
                assert_eq!(mapped_entry.id, dto.id);
            }
            other => panic!("expected MergeQueueChanged, got {other:?}"),
        }
    }
}
