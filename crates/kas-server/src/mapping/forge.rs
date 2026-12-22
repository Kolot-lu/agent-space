//! Forge settings, repository mapping and links on the wire. Tokens never appear: the
//! connection carries only the id of the project secret that holds one.

use super::ids::{parse_repo_id, parse_secret_id, project_id_out};
use super::time::unix_millis;
use kas_app::ForgeAccount;
use kas_domain::{
    CiState, ForgeConnection, ForgeKind, ForgeLink, ForgeLinkKind, ForgeOption, ForgeOptions,
    ForgeRepoMap, ForgeSettings, ForgeSlug, PrState, Project, RepoId,
};
use kas_protocol::{
    self as wire, ApiError, ErrorCode, ForgeAccountDto, ForgeCiDto, ForgeConnectionDto,
    ForgeKindDto, ForgeLinkDto, ForgeLinkKindDto, ForgeMappedFrom, ForgeMergeOptionsDto,
    ForgePrState, ForgeRepoDto, ForgeRepoMapDto, ForgeSettingsDto, ForgeViewDto,
};

/// The Integrations view of `project`: settings, every repository with its mapping, links.
#[must_use]
pub(crate) fn forge_view(
    project: &Project,
    slugs: &[(RepoId, Option<ForgeSlug>)],
    links: &[ForgeLink],
) -> ForgeViewDto {
    let settings = project.forge();
    ForgeViewDto {
        settings: settings_out(settings),
        repos: project
            .repos()
            .iter()
            .map(|repo| repo_row(repo, settings, slugs))
            .collect(),
        links: links.iter().map(forge_link).collect(),
    }
}

fn repo_row(
    repo: &kas_domain::Repo,
    settings: &ForgeSettings,
    slugs: &[(RepoId, Option<ForgeSlug>)],
) -> ForgeRepoDto {
    let slug = slugs
        .iter()
        .find(|(id, _)| *id == repo.id())
        .and_then(|(_, slug)| slug.as_ref());
    let overridden = settings.repos().iter().any(|map| map.repo() == repo.id());
    ForgeRepoDto {
        repo: wire::RepoId::new(repo.id().to_string()),
        repo_name: repo.name().to_string(),
        slug: slug.map(|slug| slug.as_str().to_owned()),
        mapped_from: slug.map(|_| {
            if overridden {
                ForgeMappedFrom::Override
            } else {
                ForgeMappedFrom::Remote
            }
        }),
    }
}

/// Maps a domain forge link to the wire DTO.
#[must_use]
pub(crate) fn forge_link(link: &ForgeLink) -> ForgeLinkDto {
    ForgeLinkDto {
        id: wire::ForgeLinkId::new(link.id().to_string()),
        project: project_id_out(link.project()),
        task: wire::TaskId::new(link.task().to_string()),
        repo: wire::RepoId::new(link.repo().to_string()),
        kind: link_kind(link.kind()),
        number: link.number(),
        url: link.url().to_owned(),
        state: pr_state(link.state()),
        ci: ci_state(link.ci()),
        blocked: link.blocked().map(str::to_owned),
        synced_at: unix_millis(link.synced_at()),
    }
}

/// Maps the token owner reported by the forge.
#[must_use]
pub(crate) fn forge_account(account: ForgeAccount) -> ForgeAccountDto {
    ForgeAccountDto {
        login: account.login,
        scopes: account.scopes,
    }
}

/// Maps wire settings into validated domain settings.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] for bad ids, URLs or slugs and for settings the domain
/// refuses (http base URL, label length, duplicate repo mapping).
pub(crate) fn settings_in(dto: &ForgeSettingsDto) -> Result<ForgeSettings, ApiError> {
    let connection = dto.connection.as_ref().map(connection_in).transpose()?;
    let repos = dto
        .repos
        .iter()
        .map(repo_map_in)
        .collect::<Result<Vec<_>, _>>()?;
    let options = ForgeOptions::default()
        .with(ForgeOption::PrOnApprove, dto.pr_on_approve)
        .with(ForgeOption::CommentsToFixTasks, dto.comments_to_fix_tasks)
        .with(ForgeOption::RequireCiGreen, dto.merge.require_ci_green)
        .with(
            ForgeOption::DeleteBranchAfterMerge,
            dto.merge.delete_branch_after_merge,
        );
    ForgeSettings::from_parts(connection, repos, dto.import_label.as_deref(), options)
        .map_err(|err| bad_request(&err))
}

fn settings_out(settings: &ForgeSettings) -> ForgeSettingsDto {
    ForgeSettingsDto {
        connection: settings.connection().map(connection_out),
        repos: settings
            .repos()
            .iter()
            .map(|map| ForgeRepoMapDto {
                repo: wire::RepoId::new(map.repo().to_string()),
                slug: map.slug().as_str().to_owned(),
            })
            .collect(),
        import_label: settings.import_label().map(str::to_owned),
        pr_on_approve: settings.pr_on_approve(),
        comments_to_fix_tasks: settings.comments_to_fix_tasks(),
        merge: ForgeMergeOptionsDto {
            require_ci_green: settings.require_ci_green(),
            delete_branch_after_merge: settings.delete_branch_after_merge(),
        },
    }
}

fn connection_out(conn: &ForgeConnection) -> ForgeConnectionDto {
    ForgeConnectionDto {
        kind: match conn.kind() {
            ForgeKind::GitHub => ForgeKindDto::GitHub,
            ForgeKind::GitLab => ForgeKindDto::GitLab,
        },
        api_base: conn.api_base().to_string(),
        token: wire::SecretId::new(conn.token().to_string()),
        account: conn.account().map(str::to_owned),
    }
}

fn connection_in(dto: &ForgeConnectionDto) -> Result<ForgeConnection, ApiError> {
    let kind = match dto.kind {
        ForgeKindDto::GitHub => ForgeKind::GitHub,
        ForgeKindDto::GitLab => ForgeKind::GitLab,
    };
    let api_base = dto
        .api_base
        .parse()
        .map_err(|err| bad_request_text(format!("invalid API base URL: {err}")))?;
    ForgeConnection::new(kind, api_base, parse_secret_id(&dto.token)?)
        .map_err(|err| bad_request(&err))
}

fn repo_map_in(dto: &ForgeRepoMapDto) -> Result<ForgeRepoMap, ApiError> {
    let slug = ForgeSlug::try_from(dto.slug.clone()).map_err(|err| bad_request(&err))?;
    Ok(ForgeRepoMap::new(parse_repo_id(&dto.repo)?, slug))
}

fn link_kind(kind: &ForgeLinkKind) -> ForgeLinkKindDto {
    match kind {
        ForgeLinkKind::Issue => ForgeLinkKindDto::Issue,
        ForgeLinkKind::PullRequest { branch, head_sha } => ForgeLinkKindDto::PullRequest {
            branch: branch.clone(),
            head_sha: head_sha.clone(),
        },
        ForgeLinkKind::Thread { pr, thread_id } => ForgeLinkKindDto::Thread {
            pr: *pr,
            thread_id: thread_id.clone(),
        },
        ForgeLinkKind::CiFailure { pr, head_sha } => ForgeLinkKindDto::CiFailure {
            pr: *pr,
            head_sha: head_sha.clone(),
        },
    }
}

const fn pr_state(state: PrState) -> ForgePrState {
    match state {
        PrState::Open => ForgePrState::Open,
        PrState::Merged => ForgePrState::Merged,
        PrState::Closed => ForgePrState::Closed,
    }
}

fn ci_state(ci: &CiState) -> ForgeCiDto {
    match ci {
        CiState::None => ForgeCiDto::None,
        CiState::Pending => ForgeCiDto::Pending,
        CiState::Success => ForgeCiDto::Success,
        CiState::Failure { checks } => ForgeCiDto::Failure {
            checks: checks.clone(),
        },
    }
}

fn bad_request(err: &kas_domain::DomainError) -> ApiError {
    bad_request_text(err.to_string())
}

fn bad_request_text(message: String) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message,
    }
}
