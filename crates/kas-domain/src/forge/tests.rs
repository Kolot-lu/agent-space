//! Domain tests for forge slugs, settings and links.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{
    CiState, ForgeConnection, ForgeKind, ForgeLink, ForgeLinkKind, ForgeOption, ForgeOptions,
    ForgeRepoMap, ForgeSettings, ForgeSlug, NewForgeLink, PrState,
};
use crate::{DomainError, ForgeLinkId, ProjectId, RepoId, SecretId, TaskId};
use time::OffsetDateTime;
use url::Url;
use uuid::Uuid;

fn https(url: &str) -> Url {
    Url::parse(url).expect("url")
}

fn secret() -> SecretId {
    SecretId::from_uuid(Uuid::from_u128(9))
}

#[test]
fn slug_table_parses_https_ssh_and_subgroups() {
    let cases = [
        ("https://github.com/acme/widget.git", "acme/widget"),
        ("https://github.com/acme/widget", "acme/widget"),
        ("git@github.com:acme/widget.git", "acme/widget"),
        ("ssh://git@github.com/acme/widget.git", "acme/widget"),
        (
            "ssh://git@gitlab.com:22/group/sub/name.git",
            "group/sub/name",
        ),
        ("https://gitlab.com/group/sub/name.git", "group/sub/name"),
        ("git@gitlab.com:group/sub/name.git", "group/sub/name"),
        ("https://git.example.com/acme/tools.git", "acme/tools"),
    ];
    for (remote, expected) in cases {
        let slug = ForgeSlug::parse_remote(remote).expect(remote);
        assert_eq!(slug.as_str(), expected, "{remote}");
    }
}

#[test]
fn slug_rejects_short_or_invalid_paths() {
    assert!(ForgeSlug::new("only-one").is_err());
    assert!(ForgeSlug::new("acme/").is_err());
    assert!(ForgeSlug::new("acme/bad name").is_err());
    assert!(ForgeSlug::parse_remote("http://github.com/acme/widget.git").is_err());
    assert!(ForgeSlug::parse_remote("not-a-remote").is_err());
}

#[test]
fn api_base_must_be_https() {
    let err = ForgeConnection::new(ForgeKind::GitHub, https("http://api.github.com"), secret())
        .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "api_base",
            reason: "must be https",
        }
    );
    assert!(
        ForgeConnection::new(
            ForgeKind::GitLab,
            https("https://gitlab.example.com/api/v4"),
            secret(),
        )
        .is_ok()
    );
}

#[test]
fn import_label_length_is_bounded() {
    let too_long = "x".repeat(51);
    let err = ForgeSettings::from_parts(None, Vec::new(), Some(&too_long), ForgeOptions::default())
        .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "import_label",
            reason: "must be 1..=50 characters",
        }
    );
    assert!(
        ForgeSettings::from_parts(None, Vec::new(), Some("kas"), ForgeOptions::default()).is_ok()
    );
    assert!(
        ForgeSettings::from_parts(None, Vec::new(), Some(""), ForgeOptions::default()).is_err()
    );
}

#[test]
fn repo_maps_must_be_unique() {
    let repo = RepoId::from_uuid(Uuid::from_u128(3));
    let slug = ForgeSlug::new("acme/widget").unwrap();
    let maps = vec![
        ForgeRepoMap::new(repo, slug.clone()),
        ForgeRepoMap::new(repo, slug),
    ];
    assert!(ForgeSettings::from_parts(None, maps, None, ForgeOptions::default()).is_err());
}

#[test]
fn forge_link_rejects_zero_number() {
    let err = ForgeLink::new(sample_link(0)).unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "number",
            reason: "must be greater than zero",
        }
    );
}

#[test]
fn forge_link_round_trips_restore() {
    let link = ForgeLink::new(sample_link(12)).expect("link");
    assert_eq!(link.number(), 12);
    assert_eq!(link.state(), PrState::Open);
    assert!(matches!(link.kind(), ForgeLinkKind::Issue));
    assert_eq!(link.ci(), &CiState::None);
}

fn sample_link(number: u64) -> NewForgeLink {
    NewForgeLink {
        kind: ForgeLinkKind::Issue,
        number,
        url: "https://github.com/acme/widget/issues/12".into(),
        repo: RepoId::from_uuid(Uuid::from_u128(4)),
        task: TaskId::from_uuid(Uuid::from_u128(3)),
        project: ProjectId::from_uuid(Uuid::from_u128(2)),
        id: ForgeLinkId::from_uuid(Uuid::from_u128(1)),
        state: PrState::Open,
        ci: CiState::None,
        blocked: None,
        synced_at: OffsetDateTime::UNIX_EPOCH,
        cursor: None,
    }
}

#[test]
fn stored_connection_with_http_base_is_rejected_on_load() {
    let json = serde_json::json!({
        "kind": "git_hub",
        "api_base": "http://api.github.com/",
        "token": secret(),
        "account": null,
    });
    assert!(serde_json::from_value::<ForgeConnection>(json).is_err());
}

#[test]
fn options_switch_independently() {
    let options = ForgeOptions::default().with(ForgeOption::RequireCiGreen, false);
    let settings = ForgeSettings::from_parts(None, Vec::new(), None, options).unwrap();
    assert!(settings.pr_on_approve());
    assert!(settings.comments_to_fix_tasks());
    assert!(!settings.require_ci_green());
    assert!(settings.delete_branch_after_merge());
}
