use super::*;
use crate::{AgentId, DomainError};
use uuid::Uuid;

fn agent() -> AgentId {
    AgentId::from_uuid(Uuid::from_u128(1))
}

fn queued() -> CommandStatus {
    CommandStatus::Queued {
        position: 1,
        reason: QueueReason::HeavyCap { running: 2, cap: 2 },
    }
}

fn running() -> CommandStatus {
    CommandStatus::Running { pid: Some(42) }
}

#[test]
fn allowed_transitions() {
    let cases: &[(CommandStatus, CommandStep, CommandStatus)] = &[
        (
            queued(),
            CommandStep::Requeue {
                position: 2,
                reason: QueueReason::Memory { used_percent: 90 },
            },
            CommandStatus::Queued {
                position: 2,
                reason: QueueReason::Memory { used_percent: 90 },
            },
        ),
        (
            queued(),
            CommandStep::Start { pid: Some(7) },
            CommandStatus::Running { pid: Some(7) },
        ),
        (
            running(),
            CommandStep::Exit { code: 0 },
            CommandStatus::Exited { code: 0 },
        ),
        (
            queued(),
            CommandStep::Fail {
                message: "spawn failed".into(),
            },
            CommandStatus::Failed {
                message: "spawn failed".into(),
            },
        ),
        (
            running(),
            CommandStep::Fail {
                message: "io error".into(),
            },
            CommandStatus::Failed {
                message: "io error".into(),
            },
        ),
        (
            running(),
            CommandStep::Kill {
                by: Killer::User,
                reason: "too heavy".into(),
            },
            CommandStatus::Killed {
                by: Killer::User,
                reason: "too heavy".into(),
            },
        ),
        (
            queued(),
            CommandStep::Cancel { by: Killer::Guard },
            CommandStatus::Cancelled { by: Killer::Guard },
        ),
        (
            queued(),
            CommandStep::Cancel {
                by: Killer::Coordinator(agent()),
            },
            CommandStatus::Cancelled {
                by: Killer::Coordinator(agent()),
            },
        ),
        (
            running(),
            CommandStep::Kill {
                by: Killer::Agent(agent()),
                reason: "stop".into(),
            },
            CommandStatus::Killed {
                by: Killer::Agent(agent()),
                reason: "stop".into(),
            },
        ),
    ];
    for (from, step, expected) in cases {
        assert_eq!(from.transition(step.clone()).unwrap(), *expected);
    }
}

#[test]
fn refused_transitions() {
    let finished = [
        CommandStatus::Exited { code: 0 },
        CommandStatus::Failed {
            message: "x".into(),
        },
        CommandStatus::Killed {
            by: Killer::User,
            reason: "r".into(),
        },
        CommandStatus::Cancelled { by: Killer::User },
    ];
    let steps = [
        CommandStep::Start { pid: None },
        CommandStep::Exit { code: 1 },
        CommandStep::Cancel { by: Killer::User },
        CommandStep::Kill {
            by: Killer::User,
            reason: "x".into(),
        },
        CommandStep::Requeue {
            position: 1,
            reason: QueueReason::Load { load_percent: 99 },
        },
    ];
    for from in &finished {
        for step in &steps {
            assert_eq!(
                from.transition(step.clone()).unwrap_err(),
                DomainError::InvalidTransition {
                    machine: "command",
                    from: from.name(),
                    command: step.name(),
                }
            );
        }
    }
    let err = running()
        .transition(CommandStep::Cancel { by: Killer::User })
        .unwrap_err();
    assert_eq!(
        err,
        DomainError::InvalidTransition {
            machine: "command",
            from: "running",
            command: "cancel",
        }
    );
    let err = queued()
        .transition(CommandStep::Exit { code: 0 })
        .unwrap_err();
    assert_eq!(
        err,
        DomainError::InvalidTransition {
            machine: "command",
            from: "queued",
            command: "exit",
        }
    );
    let err = queued()
        .transition(CommandStep::Kill {
            by: Killer::User,
            reason: "x".into(),
        })
        .unwrap_err();
    assert_eq!(
        err,
        DomainError::InvalidTransition {
            machine: "command",
            from: "queued",
            command: "kill",
        }
    );
}

#[test]
fn is_finished_matches_terminals() {
    assert!(!queued().is_finished());
    assert!(!running().is_finished());
    assert!(CommandStatus::Exited { code: 0 }.is_finished());
    assert!(
        CommandStatus::Failed {
            message: "x".into()
        }
        .is_finished()
    );
    assert!(
        CommandStatus::Killed {
            by: Killer::User,
            reason: "r".into()
        }
        .is_finished()
    );
    assert!(CommandStatus::Cancelled { by: Killer::User }.is_finished());
}
