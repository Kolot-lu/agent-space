//! Per-provider login/logout argv plans.

use super::{claude, cursor};
use kas_app::{AppError, AppResult};
use kas_domain::ProviderId;
use std::path::Path;
use std::time::Duration;

pub(super) type LoginArgs = &'static [&'static str];
pub(super) type LoginEnv = &'static [(&'static str, &'static str)];

pub(super) struct LoginPlan {
    pub(super) args: LoginArgs,
    pub(super) env: LoginEnv,
    pub(super) wait: Duration,
    pub(super) no_url: Option<String>,
}

pub(super) fn login_plan(
    provider: &ProviderId,
    binary: &Path,
    default_wait: Duration,
) -> AppResult<LoginPlan> {
    match provider.as_str() {
        "claude" => Ok(LoginPlan {
            args: claude::login_args(),
            env: &[],
            wait: default_wait.min(claude::URL_WAIT),
            no_url: Some(claude::no_url_message(binary)),
        }),
        "cursor" => Ok(LoginPlan {
            args: cursor::login_args(),
            env: cursor::login_env(),
            wait: default_wait.min(cursor::URL_WAIT),
            no_url: None,
        }),
        other => Err(AppError::Validation(format!(
            "sign-in is not supported for provider `{other}`"
        ))),
    }
}

pub(super) fn logout_args(provider: &ProviderId) -> AppResult<LoginArgs> {
    match provider.as_str() {
        "claude" => Ok(claude::logout_args()),
        "cursor" => Ok(cursor::logout_args()),
        other => Err(AppError::Validation(format!(
            "sign-out everywhere is not supported for provider `{other}`"
        ))),
    }
}
