#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use kas_domain::SecretValue;

fn auth() -> PushAuth {
    PushAuth {
        username: "x-access-token".into(),
        token: SecretValue::new("seed-token-value").expect("token"),
    }
}

#[test]
fn argv_has_no_token_force_or_credentials() {
    let args = push_args("https://github.com/acme/app.git", "kas/worker");
    let joined = args.join(" ");
    assert!(!joined.contains("seed-token-value"));
    assert!(!joined.contains("--force"));
    assert!(!args.iter().any(|item| item.starts_with('+')));
    assert!(args.contains(&"refs/heads/kas/worker:refs/heads/kas/worker".to_owned()));
    assert!(args.contains(&"credential.helper=".to_owned()));
    assert!(!args.iter().any(|item| item.contains('@')));
}

#[tokio::test]
async fn token_lives_only_in_child_env_and_disables_prompts() {
    let dir = AskpassDir::create().await.expect("dir");
    let env = push_env(Some(&dir), Some(&auth()));
    let find = |key: &str| {
        env.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(
        find("GIT_TERMINAL_PROMPT").as_deref(),
        Some(OsStr::new("0"))
    );
    assert_eq!(
        find("KAS_PUSH_USER").as_deref(),
        Some(OsStr::new("x-access-token"))
    );
    assert_eq!(
        find("KAS_PUSH_TOKEN").as_deref(),
        Some(OsStr::new("seed-token-value"))
    );
    assert!(find("GIT_ASKPASS").is_some());
    let none = push_env(None, None);
    assert!(none.iter().all(|(name, _)| *name != "KAS_PUSH_TOKEN"));
}

#[tokio::test]
async fn askpass_dir_is_private_and_removed_on_drop() {
    let dir = AskpassDir::create().await.expect("dir");
    let script = dir.script();
    let folder = script.parent().expect("parent").to_path_buf();
    assert!(script.exists());
    assert!(
        !std::fs::read_to_string(&script)
            .expect("body")
            .contains("seed-token")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&folder)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
        let file = std::fs::metadata(&script)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file, 0o700);
    }
    drop(dir);
    assert!(!folder.exists());
}

#[test]
fn remote_with_credentials_is_refused() {
    assert!(check_remote("https://user:pw@github.com/acme/app.git").is_err());
    assert!(check_remote("https://token@github.com/acme/app.git").is_err());
    assert!(check_remote("--upload-pack=evil").is_err());
    assert!(check_remote("").is_err());
    assert!(check_remote("https://github.com/acme/app.git").is_ok());
    assert!(check_remote("git@github.com:acme/app.git").is_ok());
}

#[test]
fn refusal_text_is_redacted_and_classified() {
    let stderr = " ! [rejected] kas/x -> kas/x (non-fast-forward)\nremote: seed-token-value\n";
    let redacted = redact(stderr, Some(&auth()));
    assert!(!redacted.contains("seed-token-value"));
    assert!(is_refusal(&redacted));
    assert!(refusal_reason(&redacted).contains("non-fast-forward"));
    assert!(!is_refusal("fatal: could not resolve host"));
}
