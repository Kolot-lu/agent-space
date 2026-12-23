//! Builds the real [`ServiceContext`] for the running OS user.

use super::service_cmd::{ServiceContext, resolve_default_data_dir};
use kas_runtime::service::{CommandExec, ServiceEnv, ServiceKind};

/// Context for the current user: home, config folder, login name, user id and this binary.
pub(super) fn os_context(
    kind: ServiceKind,
    exec: &dyn CommandExec,
) -> Result<ServiceContext<'_>, String> {
    let dirs = directories::BaseDirs::new().ok_or("could not find the home directory")?;
    let home = dirs.home_dir().to_path_buf();
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .map_err(|_| "could not find the user name".to_owned())?;
    let exe = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_err(|e| format!("could not resolve the kas binary path: {e}"))?;
    Ok(ServiceContext {
        kind,
        exec,
        env: ServiceEnv {
            config_home: dirs.config_dir().to_path_buf(),
            uid: user_id(&home),
            home,
            user,
        },
        exe,
        default_data_dir: resolve_default_data_dir()?,
        path: std::env::var("PATH").ok(),
        env_token: std::env::var("KAS_UI_TOKEN").ok(),
    })
}

#[cfg(unix)]
fn user_id(home: &std::path::Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(home).ok().map(|meta| meta.uid())
}

#[cfg(not(unix))]
fn user_id(_home: &std::path::Path) -> Option<u32> {
    None
}
