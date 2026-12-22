//! OS user-presence prompt via subprocesses. Never falls back to no authentication.

use kas_app::{AppError, AppResult, UserPresence, UserPresenceOutcome};
use std::process::Stdio;
use tokio::process::Command;

/// Presence check that talks to the OS prompt tools available on this machine.
#[derive(Debug, Default)]
pub struct OsUserPresence;

#[async_trait::async_trait]
impl UserPresence for OsUserPresence {
    async fn confirm(&self, reason: &str) -> AppResult<UserPresenceOutcome> {
        confirm_os(reason).await
    }
}

async fn confirm_os(reason: &str) -> AppResult<UserPresenceOutcome> {
    #[cfg(target_os = "macos")]
    {
        return confirm_macos(reason).await;
    }
    #[cfg(target_os = "linux")]
    {
        return confirm_linux(reason).await;
    }
    #[cfg(target_os = "windows")]
    {
        return confirm_windows(reason).await;
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = reason;
        Ok(UserPresenceOutcome::Unavailable)
    }
}

/// Seconds the user has to answer the prompt.
#[cfg(target_os = "macos")]
const PROMPT_SECS: u64 = 60;

#[cfg(target_os = "macos")]
async fn confirm_macos(reason: &str) -> AppResult<UserPresenceOutcome> {
    let child = Command::new("osascript")
        .args(["-l", "JavaScript", "-e", MACOS_SCRIPT, "--", reason])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| AppError::Runtime(format!("user presence prompt: {err}")))?;
    let wait = std::time::Duration::from_secs(PROMPT_SECS + 5);
    let Ok(result) = tokio::time::timeout(wait, child.wait_with_output()).await else {
        return Ok(UserPresenceOutcome::Refused);
    };
    let output = result.map_err(|err| AppError::Runtime(format!("user presence prompt: {err}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(match stdout.trim() {
        "allowed" => UserPresenceOutcome::Allowed,
        "unavailable" => UserPresenceOutcome::Unavailable,
        _ => UserPresenceOutcome::Refused,
    })
}

/// Policy 2 is device-owner authentication: Touch ID or the account password.
/// The reason arrives as `argv[0]`, never inside the script text.
#[cfg(target_os = "macos")]
const MACOS_SCRIPT: &str = "function run(argv) {\
  ObjC.import('LocalAuthentication');\
  var ctx = $.LAContext.alloc.init;\
  var err = $();\
  if (!ctx.canEvaluatePolicyError(2, err)) { return 'unavailable'; }\
  var done = false; var ok = false;\
  ctx.evaluatePolicyLocalizedReasonReply(2, argv[0], function(success, error) { ok = success; done = true; });\
  var deadline = Date.now() + 60000;\
  while (!done && Date.now() < deadline) {\
    $.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(0.05));\
  }\
  return (done && ok) ? 'allowed' : 'refused';\
}";

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::MACOS_SCRIPT;

    #[test]
    fn script_takes_the_reason_as_an_argument() {
        assert!(MACOS_SCRIPT.contains("argv[0]"));
        assert!(MACOS_SCRIPT.contains("canEvaluatePolicyError(2"));
        assert!(!MACOS_SCRIPT.contains("{escaped}"));
        assert!(!MACOS_SCRIPT.contains("Reveal"));
    }
}

#[cfg(target_os = "linux")]
async fn confirm_linux(reason: &str) -> AppResult<UserPresenceOutcome> {
    let _ = reason;
    if which("pkcheck").is_none() {
        return Ok(UserPresenceOutcome::Unavailable);
    }
    let pid = std::process::id().to_string();
    let output = Command::new("pkcheck")
        .args([
            "--action-id",
            "org.freedesktop.policykit.exec",
            "--process",
            &pid,
            "--allow-user-interaction",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|err| AppError::Runtime(format!("user presence prompt: {err}")))?;
    if output.status.success() {
        Ok(UserPresenceOutcome::Allowed)
    } else {
        Ok(UserPresenceOutcome::Refused)
    }
}

#[cfg(target_os = "windows")]
async fn confirm_windows(reason: &str) -> AppResult<UserPresenceOutcome> {
    let _ = reason;
    Ok(UserPresenceOutcome::Unavailable)
}

#[cfg(target_os = "linux")]
fn which(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        let candidate = dir.join(name);
        candidate.is_file().then_some(candidate)
    })
}
