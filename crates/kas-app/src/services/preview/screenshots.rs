//! Preview screenshots: capture a detected server's page and keep the latest shots per agent.

use super::service::PreviewService;
use super::types::ServerState;
use crate::ports::{PreviewRepo, ScreenshotLink, ScreenshotTaker};
use crate::services::attachment::AttachmentService;
use crate::services::lookup::not_found;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{AgentId, Attachment, ServerKind};
use std::sync::Arc;
use time::OffsetDateTime;

/// Window size of a shot when the caller gives none.
pub const DEFAULT_SIZE: (u32, u32) = (1440, 900);
/// Page time waited before a shot when the caller gives none.
pub const DEFAULT_WAIT_MS: u32 = 1500;
const WIDTH_RANGE: (u32, u32) = (320, 3840);
const HEIGHT_RANGE: (u32, u32) = (240, 2160);

/// What the screenshot feature needs besides the shared dependencies.
pub struct ScreenshotPorts {
    /// Screenshot links and the browser setting.
    pub repo: Arc<dyn PreviewRepo>,
    /// The headless browser.
    pub taker: Arc<dyn ScreenshotTaker>,
    /// Name of this device, shown when no browser is installed.
    pub device_name: String,
}

/// One screenshot request; unset fields take the defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScreenshotRequest {
    /// Port of a live server of the agent.
    pub port: u16,
    /// Page path starting with `/`; `/` when unset.
    pub path: Option<String>,
    /// Window width in pixels, clamped to 320..=3840.
    pub width: Option<u32>,
    /// Window height in pixels, clamped to 240..=2160.
    pub height: Option<u32>,
    /// Page time to wait before the shot, in milliseconds.
    pub wait_ms: Option<u32>,
}

impl PreviewService {
    /// Enables screenshots; without it every screenshot call fails with a validation error.
    /// Only the first call has an effect.
    pub fn attach_screenshots(&self, ports: ScreenshotPorts) {
        let _ = self.screenshots.set(ports);
    }

    /// Takes a PNG of `request` on a live server of `agent` and links it to the agent.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown agent or a port that is not a live server of it;
    /// [`AppError::Validation`] for a database, a path not starting with `/` or no installed
    /// browser; runtime and storage failures otherwise.
    pub async fn capture(
        &self,
        scope: ProjectScope,
        agent: AgentId,
        request: ScreenshotRequest,
    ) -> AppResult<Attachment> {
        let ports = self.ports_for_screenshots()?;
        let path = request.path.unwrap_or_else(|| "/".to_owned());
        if !path.starts_with('/') {
            return Err(AppError::Validation("Path must start with `/`.".into()));
        }
        let servers = self.list(scope, agent).await?;
        let server = servers
            .iter()
            .find(|server| server.port == request.port && server.state == ServerState::Up)
            .ok_or_else(|| AppError::NotFound {
                entity: "server",
                id: format!("port {}", request.port),
            })?;
        if server.kind == ServerKind::Database {
            return Err(AppError::Validation(
                "Databases have no page to capture.".into(),
            ));
        }
        let configured = ports.repo.browser_path().await?;
        if ports.taker.browser(configured.as_deref()).is_none() {
            return Err(AppError::Validation(no_browser(&ports.device_name)));
        }
        let size = (
            request
                .width
                .map_or(DEFAULT_SIZE.0, |w| clamp(w, WIDTH_RANGE)),
            request
                .height
                .map_or(DEFAULT_SIZE.1, |h| clamp(h, HEIGHT_RANGE)),
        );
        let url = format!("http://127.0.0.1:{}{path}", request.port);
        let wait_ms = request.wait_ms.unwrap_or(DEFAULT_WAIT_MS);
        let png = ports.taker.capture(&url, size, wait_ms).await?;
        let found = not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )?;
        let now = self.deps.clock.now();
        let name = format!("preview-{}-{}.png", request.port, stamp(now));
        let attachment = AttachmentService::new(self.deps.clone())
            .add_bytes(found.project_id(), name, Some("image/png".into()), png)
            .await?;
        ports
            .repo
            .save_screenshot(&ScreenshotLink {
                attachment: attachment.id(),
                agent,
                port: request.port,
                path,
                created_at: now,
            })
            .await?;
        Ok(attachment)
    }

    /// The newest `limit` screenshots of `agent`, newest first.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown agent or one outside `scope`; storage failures.
    pub async fn list_screenshots(
        &self,
        scope: ProjectScope,
        agent: AgentId,
        limit: usize,
    ) -> AppResult<Vec<Attachment>> {
        let ports = self.ports_for_screenshots()?;
        let found = not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )?;
        scope.check(found)?;
        let ids = ports.repo.list_screenshots(agent, limit).await?;
        let mut shots = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(attachment) = self.deps.attachments.get(id).await? {
                shots.push(attachment);
            }
        }
        Ok(shots)
    }

    /// The browser path set in Preview settings.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn browser_path(&self) -> AppResult<Option<String>> {
        self.ports_for_screenshots()?.repo.browser_path().await
    }

    /// Sets the browser path; an empty or blank string clears it. Returns the stored value.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn set_browser_path(&self, path: Option<String>) -> AppResult<Option<String>> {
        let path = path
            .map(|raw| raw.trim().to_owned())
            .filter(|raw| !raw.is_empty());
        self.ports_for_screenshots()?
            .repo
            .set_browser_path(path.clone())
            .await?;
        Ok(path)
    }

    /// One Doctor line: the browser found, or why screenshots are unavailable.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn browser_report(&self) -> AppResult<Result<String, String>> {
        let ports = self.ports_for_screenshots()?;
        let configured = ports.repo.browser_path().await?;
        Ok(match ports.taker.browser(configured.as_deref()) {
            Some(path) => Ok(path.display().to_string()),
            None => Err(no_browser(&ports.device_name)),
        })
    }

    fn ports_for_screenshots(&self) -> AppResult<&ScreenshotPorts> {
        self.screenshots
            .get()
            .ok_or_else(|| AppError::Validation("Screenshots are not available.".into()))
    }
}

fn no_browser(device: &str) -> String {
    format!(
        "No Chrome, Chromium or Edge found on {device}. Install one or set Preview → Browser path."
    )
}

fn clamp(value: u32, (low, high): (u32, u32)) -> u32 {
    value.clamp(low, high)
}

/// `yyyymmdd-hhmmss` in UTC.
fn stamp(at: OffsetDateTime) -> String {
    let at = at.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}
