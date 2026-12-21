//! Per-provider login/logout argv plans from profile setup data.

use crate::profiles::setup_spec_for;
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
    let spec = setup_spec_for(provider.as_str()).ok_or_else(|| {
        AppError::Validation(format!(
            "sign-in is not supported for provider `{}`",
            provider.as_str()
        ))
    })?;
    let no_url = spec
        .login_no_url_template
        .map(|template| template.replace("{binary}", &binary.display().to_string()));
    Ok(LoginPlan {
        args: spec.login_argv,
        env: spec.login_env,
        wait: default_wait.min(spec.login_url_wait),
        no_url,
    })
}

pub(super) fn logout_args(provider: &ProviderId) -> AppResult<LoginArgs> {
    let spec = setup_spec_for(provider.as_str()).ok_or_else(|| {
        AppError::Validation(format!(
            "sign-out everywhere is not supported for provider `{}`",
            provider.as_str()
        ))
    })?;
    Ok(spec.logout_argv)
}
