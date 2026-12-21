//! Attachment list and lookup tools, available on both toolsets.

use crate::format::{map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_attachment_id, project_scope};
use crate::tools::args::{GetAttachmentArgs, ListAttachmentsArgs};

const DEFAULT_ATTACHMENT_LIST: usize = 20;
const MAX_ATTACHMENT_LIST: usize = 100;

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
        description = "Unpack a zip / tar / tar.gz attachment into its own folder (links and device files are skipped). Read the files from the returned folder."
    )]
    async fn unpack_attachment(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetAttachmentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id) = caller_and_attachment(&ctx, &self.tokens, &args.id)?;
        Ok(map_app_result(
            self.app
                .attachments()
                .unpack(project_scope(&caller), id)
                .await,
            |unpacked| text_ok(crate::format::format_unpacked(&unpacked)),
        ))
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
