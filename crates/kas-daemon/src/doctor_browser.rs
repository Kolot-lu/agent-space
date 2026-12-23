//! Doctor row for the screenshot browser.

use kas_app::{PreviewService, ToolHealth};

/// The Doctor row for the screenshot browser: the path found, or the "no browser" text.
pub(crate) async fn browser_health(preview: &PreviewService) -> ToolHealth {
    let name = "browser".to_owned();
    match preview.browser_report().await {
        Ok(Ok(path)) => ToolHealth {
            name,
            installed: true,
            version: Some(path),
            fix_hint: None,
        },
        Ok(Err(message)) => ToolHealth {
            name,
            installed: false,
            version: None,
            fix_hint: Some(message),
        },
        Err(err) => ToolHealth {
            name,
            installed: false,
            version: None,
            fix_hint: Some(err.to_string()),
        },
    }
}
