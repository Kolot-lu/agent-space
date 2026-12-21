//! Attachment list and lookup tools, available on both toolsets.

use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_attachment_id, project_scope};
use crate::tools::args::{GetAttachmentArgs, ListAttachmentsArgs};
use kas_app::ProjectScope;
use kas_domain::{ChangeAuthor, ChangeClass, ChangeKind, RepoId};
use std::path::{Path, PathBuf};

const DEFAULT_ATTACHMENT_LIST: usize = 20;
const MAX_ATTACHMENT_LIST: usize = 100;
const WORKER_COPY: &str = "error: only the coordinator can copy into a repo";
const SETTINGS_UNAVAILABLE: &str = "settings are not available";

#[tool_router(router = attachments_router, vis = "pub(crate)")]
impl McpHandler {
    /// Newest attachments in the caller's project.
    #[tool(description = "List attachments in this project (default 20, max 100)")]
    async fn list_attachments(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListAttachmentsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let limit = args.limit.map_or(DEFAULT_ATTACHMENT_LIST, |value| {
            usize::try_from(value)
                .unwrap_or(MAX_ATTACHMENT_LIST)
                .clamp(1, MAX_ATTACHMENT_LIST)
        });
        Ok(crate::format::map_app_list(
            self.app.attachments().list(caller.project_id, limit).await,
            "(no attachments)",
            |attachment| {
                crate::format::format_attachment(
                    attachment,
                    &self
                        .app
                        .attachments()
                        .file_path(attachment)
                        .display()
                        .to_string(),
                )
            },
        ))
    }

    /// Metadata and path for one attachment in the caller's project.
    #[tool(description = "Show one attachment in this project (name, mime, size, path)")]
    async fn get_attachment(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetAttachmentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id) = caller_and_attachment(&ctx, &self.tokens, &args.id)?;
        Ok(map_app_result(
            self.app.attachments().get(project_scope(&caller), id).await,
            |attachment| {
                text_ok(crate::format::format_attachment(
                    &attachment,
                    &self
                        .app
                        .attachments()
                        .file_path(&attachment)
                        .display()
                        .to_string(),
                ))
            },
        ))
    }

    /// Unpacks a zip / tar / tar.gz attachment into its own folder.
    #[tool(
        description = "Unpack a zip / tar / tar.gz attachment into its own folder (links and device files are skipped). Read the files from the returned folder. With target, proposes copying the unpacked folder into the repo. Keep non-code material out of git: use a path that is in .gitignore or outside the code tree."
    )]
    async fn unpack_attachment(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetAttachmentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id) = caller_and_attachment(&ctx, &self.tokens, &args.id)?;
        if args.target.is_some() && caller.toolset != crate::ToolsetKind::Coordinator {
            return Ok(text_err(WORKER_COPY));
        }
        if let Some(target) = args.target.as_deref().filter(|value| !value.is_empty())
            && let Err(err) = validate_copy_target(id, target)
        {
            return Ok(app_err(&err));
        }
        let unpacked = match self
            .app
            .attachments()
            .unpack(project_scope(&caller), id)
            .await
        {
            Ok(unpacked) => unpacked,
            Err(err) => return Ok(app_err(&err)),
        };
        let unpack_text = crate::format::format_unpacked(&unpacked);
        let Some(target) = args.target.filter(|value| !value.is_empty()) else {
            return Ok(text_ok(unpack_text));
        };
        match propose_copy(&self.app, &caller, id, &target, args.repo.as_deref()).await {
            Ok(line) => Ok(text_ok(format!("{unpack_text}\n{line}"))),
            Err(err) => Ok(text_err(err)),
        }
    }
}

fn caller_and_attachment(
    ctx: &RequestContext<RoleServer>,
    tokens: &crate::TokenRegistry,
    id: &str,
) -> Result<(crate::McpCaller, kas_domain::AttachmentId), McpError> {
    let caller = caller_from_ctx(ctx, tokens)?;
    let id = parse_attachment_id(id)?;
    Ok((caller, id))
}

async fn propose_copy(
    app: &crate::McpApp,
    caller: &crate::McpCaller,
    id: kas_domain::AttachmentId,
    target: &str,
    repo: Option<&str>,
) -> Result<String, String> {
    let Some(changesets) = app.changesets() else {
        return Err(format!("error: {SETTINGS_UNAVAILABLE}"));
    };
    let project = app
        .projects()
        .get(caller.project_id)
        .await
        .map_err(|err| format!("error: {err}"))?;
    let chosen = pick_repo(&project, repo)?;
    let overwrite = app
        .attachments()
        .copy_target_exists(
            ProjectScope::Project(caller.project_id),
            id,
            chosen.id(),
            PathBuf::from(target),
        )
        .await
        .map_err(|err| format!("error: {err}"))?;
    let attachment = app
        .attachments()
        .get(ProjectScope::Project(caller.project_id), id)
        .await
        .map_err(|err| format!("error: {err}"))?;
    propose_kind(
        changesets,
        caller,
        &attachment,
        chosen,
        target,
        overwrite,
        id,
    )
    .await
}

async fn propose_kind(
    changesets: &kas_app::ChangesetService,
    caller: &crate::McpCaller,
    attachment: &kas_domain::Attachment,
    chosen: &kas_domain::Repo,
    target: &str,
    overwrite: bool,
    id: kas_domain::AttachmentId,
) -> Result<String, String> {
    let kind = ChangeKind::CopyAttachment {
        attachment: id,
        name: attachment.name().to_owned(),
        repo: chosen.id(),
        target: PathBuf::from(target),
        overwrite,
    };
    let sheet = changesets
        .propose(
            caller.project_id,
            ChangeAuthor::Agent {
                agent: caller.agent_id,
            },
            format!("copy {} into the repo", attachment.name()),
            vec![kind],
        )
        .await
        .map_err(|err| format!("error: {err}"))?;
    let class = copy_class_text(sheet.items()[0].kind(), sheet.items()[0].class());
    Ok(format!(
        "proposed copy into {}/{} ({class}) — changeset {}",
        chosen.name().as_str(),
        target,
        sheet.id()
    ))
}

fn validate_copy_target(
    id: kas_domain::AttachmentId,
    target: &str,
) -> Result<(), kas_app::AppError> {
    ChangeKind::CopyAttachment {
        attachment: id,
        name: String::new(),
        repo: "00000000-0000-0000-0000-000000000000"
            .parse()
            .map_err(|_| kas_app::AppError::Validation("invalid repo id".into()))?,
        target: PathBuf::from(target),
        overwrite: false,
    }
    .validate()?;
    Ok(())
}

fn copy_class_text(kind: &ChangeKind, class: ChangeClass) -> String {
    match class {
        ChangeClass::Safe => "safe: new folder".into(),
        ChangeClass::Sensitive => format!("needs approval: {}", copy_need_reason(kind)),
    }
}

fn copy_need_reason(kind: &ChangeKind) -> String {
    let ChangeKind::CopyAttachment {
        overwrite, target, ..
    } = kind
    else {
        return "overwrites files".into();
    };
    match (*overwrite, has_hidden_component(target)) {
        (true, true) => "overwrites files; hidden config folder".into(),
        (false, true) => "hidden config folder".into(),
        _ => "overwrites files".into(),
    }
}

fn has_hidden_component(target: &Path) -> bool {
    target
        .to_string_lossy()
        .split(['/', '\\'])
        .any(|part| part.starts_with('.'))
}

fn pick_repo<'a>(
    project: &'a kas_domain::Project,
    repo: Option<&str>,
) -> Result<&'a kas_domain::Repo, String> {
    if let Some(raw) = repo {
        let id: RepoId = raw
            .parse()
            .map_err(|_| "error: invalid repo id".to_owned())?;
        return project
            .repos()
            .iter()
            .find(|item| item.id() == id)
            .ok_or_else(|| format!("error: repo `{raw}` not found"));
    }
    match project.repos() {
        [only] => Ok(only),
        [] => Err("error: this project has no repos".into()),
        _ => Err("error: several repos; pass repo".into()),
    }
}
