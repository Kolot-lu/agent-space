//! Coordinator helpers for `get_project` / `update_project`.

use crate::tools::args::UpdateProjectArgs;
use kas_app::FolderScan;
use kas_domain::{
    IconColor, IsolationMode, Project, ProjectDescription, ProjectIcon, ProjectName, ProjectPatch,
};

pub(super) fn build_update_patch(args: &UpdateProjectArgs) -> Result<ProjectPatch, String> {
    let name = match args.name.as_deref() {
        None => None,
        Some(text) => Some(ProjectName::new(text).map_err(|err| err.to_string())?),
    };
    let description = match args.description.as_deref() {
        None => None,
        Some("") => Some(None),
        Some(text) => Some(Some(
            ProjectDescription::new(text).map_err(|err| err.to_string())?,
        )),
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
    })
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
            format!(
                "{} path={} has_commits={has_commits}",
                repo.name(),
                repo.path().display()
            )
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
