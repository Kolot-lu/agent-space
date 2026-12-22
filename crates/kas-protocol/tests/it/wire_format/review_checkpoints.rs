//! Wire round-trips for multi-repo review and checkpoint DTOs.

use kas_protocol::{
    ApproveOutcome, BranchReview, Checkpoint, CheckpointList, CheckpointTarget, OpenedPrDto,
    QueuedRepoDto, RepoCheckpoints, RepoFiles, RepoId, RepoMerge, RepoReview, ReviewTarget,
    RollbackOutcome,
};
use serde_json::json;

fn branch() -> BranchReview {
    BranchReview {
        branch: "kas/x/agent".into(),
        target: "main".into(),
        commits_ahead: 1,
        files: Vec::new(),
        uncommitted_files: 0,
        conflicts: Vec::new(),
    }
}

#[test]
fn review_target_worktrees_round_trip() {
    let value = ReviewTarget::Worktrees {
        repos: vec![RepoReview {
            repo: RepoId::new("00000000-0000-0000-0000-000000000002"),
            repo_name: "app".into(),
            review: branch(),
        }],
    };
    let json = serde_json::to_value(&value).expect("ser");
    assert_eq!(json["type"], "worktrees");
    let back: ReviewTarget = serde_json::from_value(json).expect("de");
    assert_eq!(back, value);
}

#[test]
fn approve_outcome_variants_round_trip() {
    let done = ApproveOutcome::Done {
        merges: vec![RepoMerge {
            repo: RepoId::new("00000000-0000-0000-0000-000000000002"),
            repo_name: "app".into(),
            commit: Some("abc".into()),
        }],
    };
    let partial = ApproveOutcome::Partial {
        merged: Vec::new(),
        stopped: RepoFiles {
            repo: RepoId::new("00000000-0000-0000-0000-000000000003"),
            repo_name: "web".into(),
            files: vec!["a.ts".into()],
        },
        reason: "conflicts".into(),
    };
    for value in [done, partial] {
        let json = serde_json::to_value(&value).expect("ser");
        let back: ApproveOutcome = serde_json::from_value(json).expect("de");
        assert_eq!(back, value);
    }
}

#[test]
fn approve_outcome_queued_round_trip() {
    let queued = ApproveOutcome::Queued {
        repos: vec![QueuedRepoDto {
            repo: RepoId::new("00000000-0000-0000-0000-000000000002"),
            repo_name: "app".into(),
            position: 2,
        }],
    };
    let json = serde_json::to_value(&queued).expect("ser");
    assert_eq!(json["type"], "queued");
    assert_eq!(json["repos"][0]["repo_name"], "app");
    assert_eq!(json["repos"][0]["position"], 2);
    let back: ApproveOutcome = serde_json::from_value(json).expect("de");
    assert_eq!(back, queued);
}

#[test]
fn approve_outcome_pull_requests_round_trip() {
    let opened = ApproveOutcome::PullRequests {
        prs: vec![OpenedPrDto {
            repo: RepoId::new("00000000-0000-0000-0000-000000000002"),
            repo_name: "app".into(),
            number: 7,
            url: "https://example.test/acme/app/pull/7".into(),
        }],
        merged: Vec::new(),
    };
    let json = serde_json::to_value(&opened).expect("ser");
    assert_eq!(json["type"], "pull_requests");
    assert_eq!(json["prs"][0]["number"], 7);
    assert_eq!(json["prs"][0]["repo_name"], "app");
    assert_eq!(json["merged"], json!([]));
    let back: ApproveOutcome = serde_json::from_value(json).expect("de");
    assert_eq!(back, opened);
}

#[test]
fn checkpoint_target_and_rollback_round_trip() {
    let target = CheckpointTarget::Worktrees {
        repos: vec![RepoCheckpoints {
            repo: RepoId::new("00000000-0000-0000-0000-000000000002"),
            repo_name: "app".into(),
            list: CheckpointList {
                items: vec![Checkpoint {
                    number: 1,
                    label: "snap".into(),
                    created_at: 1,
                    commit: "c".into(),
                    head: "h".into(),
                    files: 0,
                    added: 0,
                    removed: 0,
                }],
                current: Some(1),
            },
        }],
    };
    let json = serde_json::to_value(&target).expect("ser");
    assert_eq!(json["type"], "worktrees");
    let back: CheckpointTarget = serde_json::from_value(json).expect("de");
    assert_eq!(back, target);

    let outcome = RollbackOutcome {
        backup: Checkpoint {
            number: 2,
            label: "backup".into(),
            created_at: 2,
            commit: "b".into(),
            head: "h".into(),
            files: 0,
            added: 0,
            removed: 0,
        },
        paused_agent: true,
        untouched: vec!["web".into()],
    };
    let encoded = serde_json::to_value(&outcome).expect("ser");
    assert_eq!(encoded["untouched"], json!(["web"]));
    let decoded: RollbackOutcome = serde_json::from_value(encoded).expect("de");
    assert_eq!(decoded, outcome);
}
