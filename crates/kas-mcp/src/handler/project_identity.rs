//! Coordinator helpers for `get_project` / `update_project`.

use crate::app::McpApp;
use crate::format::{app_err, text_ok};
use crate::tools::args::UpdateProjectArgs;
use kas_app::{AppResult, FolderScan};
use kas_domain::{
    DomainError, IconColor, IsolationMode, PROJECT_DESCRIPTION_MAX_CHARS, Project,
    ProjectDescription, ProjectIcon, ProjectName, ProjectPatch,
};
use rmcp::model::CallToolResult;

/// Authenticates the coordinator and formats `load(project_id)` as project detail.
pub(super) async fn coord_project_view<F, Fut>(
    handler: &crate::handler::McpHandler,
    ctx: rmcp::service::RequestContext<rmcp::RoleServer>,
    load: F,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData>
where
    F: FnOnce(kas_domain::ProjectId) -> Fut,
    Fut: std::future::Future<Output = AppResult<Project>>,
{
    let caller = crate::resolve::require_coord_caller(&ctx, &handler.tokens)?;
    Ok(project_detail_result(&handler.app, load(caller.project_id).await).await)
}

/// Formats a loaded project (with optional folder scan) as a tool text result.
pub(super) async fn project_detail_result(
    app: &McpApp,
    loaded: AppResult<Project>,
) -> CallToolResult {
    let project = match loaded {
        Ok(project) => project,
        Err(err) => return app_err(&err),
    };
    let scan = app.projects().inspect_folder(project.root()).await.ok();
    text_ok(format_project_detail(&project, scan.as_ref()))
}

pub(super) fn build_update_patch(args: &UpdateProjectArgs) -> Result<ProjectPatch, String> {
    let name = match args.name.as_deref() {
        None => None,
        Some(text) => Some(ProjectName::new(text).map_err(|err| err.to_string())?),
    };
    let description = match args.description.as_deref() {
        None => None,
        Some("") => Some(None),
        Some(text) => Some(Some(parse_description(text)?)),
    };
    let icon = match (args.icon_emoji.as_deref(), args.icon_color.as_deref()) {
        (None, None) => None,
        (Some(emoji), Some(color)) => {
            let color = IconColor::parse(&color.trim().to_ascii_lowercase())
                .map_err(|err| err.to_string())?;
            Some(ProjectIcon::emoji(emoji, color).map_err(|err| err.to_string())?)
        }
        _ => {
            return Err("icon_emoji and icon_color must be set together".into());
        }
    };
    Ok(ProjectPatch {
        name,
        description,
        icon,
        storage_path: None,
    })
}

fn parse_description(text: &str) -> Result<ProjectDescription, String> {
    match ProjectDescription::new(text) {
        Ok(description) => Ok(description),
        Err(DomainError::Invalid {
            field: "description",
            reason,
        }) if reason.starts_with("too long") => Err(format!(
            "description is too long (max {PROJECT_DESCRIPTION_MAX_CHARS} characters, got {})",
            text.trim().chars().count()
        )),
        Err(err) => Err(err.to_string()),
    }
}

pub(super) fn format_project_detail(project: &Project, scan: Option<&FolderScan>) -> String {
    let description = project
        .description()
        .map_or("(none)", ProjectDescription::as_str);
    let icon = crate::format::format_icon(project.icon());
    let isolation = match project.isolation() {
        IsolationMode::InPlace => "in_place",
        IsolationMode::Worktrees => "worktrees",
    };
    let repos = project
        .repos()
        .iter()
        .map(|repo| {
            let has_commits = scan
                .and_then(|scan| {
                    scan.repos
                        .iter()
                        .find(|detected| detected.path == repo.path())
                        .map(|detected| detected.has_commits)
                })
                .unwrap_or(false);
            format_repo_line(project, repo, has_commits)
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "name={}\ndescription={}\nicon={}\nroot={}\nrepos=[{}]\nisolation={}\ncoordinator_can_edit_identity={}",
        project.name(),
        description,
        icon,
        project.root().display(),
        repos,
        isolation,
        project.coordinator_can_edit_identity()
    )
}

fn format_repo_line(project: &Project, repo: &kas_domain::Repo, has_commits: bool) -> String {
    let roles = repo
        .roles()
        .iter()
        .map(kas_domain::RoleName::as_str)
        .collect::<Vec<_>>()
        .join(",");
    let primary = if project
        .primary_repo()
        .is_some_and(|item| item.id() == repo.id())
    {
        " (primary)"
    } else {
        ""
    };
    let read = read_suffix(repo.readers().iter().map(kas_domain::RoleName::as_str));
    format!(
        "{} path={} has_commits={has_commits} roles={roles}{read}{primary}",
        repo.name(),
        repo.path().display()
    )
}

/// ` read: a, b` for roles with read-only access, empty when there are none.
pub(super) fn read_suffix<'a>(readers: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = readers.collect();
    if names.is_empty() {
        String::new()
    } else {
        format!(" read: {}", names.join(", "))
    }
}
