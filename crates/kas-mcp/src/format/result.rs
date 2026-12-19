//! Tool result helpers (success, error, list mapping).

use kas_app::AppError;
use rmcp::{ErrorData as McpError, model::CallToolResult, model::ContentBlock};

/// Successful short text result.
#[must_use]
pub(crate) fn text_ok(text: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text.into())])
}

/// Tool-level error as short text (still a `CallToolResult`, not a protocol error).
#[must_use]
pub(crate) fn text_err(text: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text.into())])
}

/// Maps [`AppError`] into a short tool error result.
#[must_use]
pub(crate) fn app_err(err: &AppError) -> CallToolResult {
    text_err(format!("error: {err}"))
}

/// Maps an [`AppResult`] into a tool result via `ok`, or [`app_err`] on failure.
#[must_use]
pub(crate) fn map_app_result<T>(
    result: Result<T, AppError>,
    ok: impl FnOnce(T) -> CallToolResult,
) -> CallToolResult {
    match result {
        Ok(value) => ok(value),
        Err(err) => app_err(&err),
    }
}

/// Joined formatted lines, or `empty` when there are none.
#[must_use]
pub(crate) fn text_lines_or_empty(
    empty: &str,
    lines: impl IntoIterator<Item = String>,
) -> CallToolResult {
    let lines: Vec<String> = lines.into_iter().collect();
    if lines.is_empty() {
        text_ok(empty)
    } else {
        text_ok(lines.join("\n"))
    }
}

/// Maps a list `AppResult` into joined lines (or `empty` / [`app_err`]).
#[must_use]
pub(crate) fn map_app_list<T>(
    result: Result<Vec<T>, AppError>,
    empty: &str,
    format: impl Fn(&T) -> String,
) -> CallToolResult {
    map_app_result(result, |items| {
        text_lines_or_empty(empty, items.iter().map(format))
    })
}

/// Invalid tool arguments.
#[must_use]
pub(crate) fn bad_args(message: impl Into<String>) -> McpError {
    McpError::invalid_params(message.into(), None)
}
