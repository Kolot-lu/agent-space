//! Browser lookup per operating system, on fake paths.

use super::lookup::{Env, Platform, candidates, find};
use std::path::{Path, PathBuf};

fn env() -> Env {
    Env {
        home: Some(PathBuf::from("/home/ann")),
        path_dirs: vec![PathBuf::from("/usr/local/bin"), PathBuf::from("/usr/bin")],
        windows_roots: vec![
            PathBuf::from("C:\\Program Files"),
            PathBuf::from("C:\\Users\\ann\\AppData\\Local"),
        ],
    }
}

fn installed(paths: &[PathBuf]) -> impl Fn(&Path) -> bool + '_ {
    move |path| paths.iter().any(|known| known == path)
}

#[test]
fn macos_checks_both_application_folders_for_each_browser() {
    let list = candidates(Platform::MacOs, &env());
    assert_eq!(
        list[0],
        PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
    );
    assert_eq!(
        list[1],
        PathBuf::from("/home/ann/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
    );
    assert!(list.contains(&PathBuf::from(
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"
    )));
    assert_eq!(list.len(), 8);
}

#[test]
fn linux_uses_path_names_then_the_snap_location() {
    let list = candidates(Platform::Linux, &env());
    assert_eq!(list[0], PathBuf::from("/usr/local/bin/google-chrome"));
    assert_eq!(list[1], PathBuf::from("/usr/bin/google-chrome"));
    assert!(list.contains(&PathBuf::from("/usr/bin/microsoft-edge")));
    assert_eq!(list.last(), Some(&PathBuf::from("/snap/bin/chromium")));
}

#[test]
fn windows_checks_chrome_then_edge_under_every_root() {
    let list = candidates(Platform::Windows, &env());
    let first: PathBuf = [
        "C:\\Program Files",
        "Google",
        "Chrome",
        "Application",
        "chrome.exe",
    ]
    .iter()
    .collect();
    assert_eq!(list[0], first);
    assert_eq!(list.len(), 4);
    assert!(list[2].to_string_lossy().ends_with("msedge.exe"));
}

#[test]
fn the_first_existing_candidate_wins() {
    let list = candidates(Platform::Linux, &env());
    let present = [
        PathBuf::from("/usr/bin/chromium"),
        PathBuf::from("/usr/bin/google-chrome"),
    ];
    let found = find(None, &list, &installed(&present));
    assert_eq!(found, Some(PathBuf::from("/usr/bin/google-chrome")));
}

#[test]
fn an_existing_override_wins_and_a_missing_one_falls_back() {
    let list = candidates(Platform::Linux, &env());
    let present = [
        PathBuf::from("/usr/bin/chromium"),
        PathBuf::from("/opt/mine/chrome"),
    ];
    assert_eq!(
        find(Some("/opt/mine/chrome"), &list, &installed(&present)),
        Some(PathBuf::from("/opt/mine/chrome"))
    );
    assert_eq!(
        find(Some("/opt/gone/chrome"), &list, &installed(&present)),
        Some(PathBuf::from("/usr/bin/chromium"))
    );
    assert_eq!(
        find(Some("  "), &list, &installed(&present)),
        Some(PathBuf::from("/usr/bin/chromium"))
    );
    assert_eq!(find(None, &list, &installed(&[])), None);
}

#[test]
fn the_arguments_follow_the_contract() {
    let args = super::chrome::args(
        "http://127.0.0.1:5173/",
        (1440, 900),
        1500,
        Path::new("/tmp/p"),
        Path::new("/tmp/s.png"),
    );
    let text: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        text,
        vec![
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--no-first-run",
            "--no-default-browser-check",
            "--user-data-dir=/tmp/p",
            "--window-size=1440,900",
            "--virtual-time-budget=1500",
            "--screenshot=/tmp/s.png",
            "http://127.0.0.1:5173/",
        ]
    );
}

#[cfg(unix)]
mod scripted {
    use super::super::chrome::{Scratch, args, run};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    fn script(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("browser.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        path
    }

    const WRITE_PNG: &str = "for a in \"$@\"; do case \"$a\" in --screenshot=*) printf '\\211PNG\\r\\n\\032\\n' > \"${a#--screenshot=}\";; esac; done";

    #[tokio::test]
    async fn a_png_written_by_the_browser_is_returned_and_the_folder_removed() {
        let dir = tempfile::tempdir().expect("temp");
        let browser = script(dir.path(), WRITE_PNG);
        let scratch = Scratch::create().expect("scratch");
        let folder = scratch.shot().parent().expect("parent").to_path_buf();
        let args = args(
            "http://127.0.0.1:1/",
            (800, 600),
            10,
            &scratch.profile(),
            &scratch.shot(),
        );
        let bytes = run(&browser, &args, &scratch.shot(), Duration::from_secs(10))
            .await
            .expect("png");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        drop(scratch);
        assert!(!folder.exists());
    }

    async fn failure(browser: &Path, shot_text: Option<&[u8]>, timeout: Duration) -> String {
        let scratch = Scratch::create().expect("scratch");
        if let Some(text) = shot_text {
            std::fs::write(scratch.shot(), text).expect("write");
        }
        let started = std::time::Instant::now();
        let err = run(browser, &[], &scratch.shot(), timeout)
            .await
            .unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(10));
        err.to_string()
    }

    #[tokio::test]
    async fn a_missing_or_foreign_file_is_an_error() {
        let dir = tempfile::tempdir().expect("temp");
        let silent = script(dir.path(), "exit 0");
        let long = Duration::from_secs(10);
        assert!(failure(&silent, None, long).await.contains("did not load"));
        let foreign = failure(&silent, Some(b"not a png"), long).await;
        assert!(foreign.contains("not a PNG"));
    }

    #[tokio::test]
    async fn a_slow_browser_is_killed_on_timeout() {
        let dir = tempfile::tempdir().expect("temp");
        let slow = script(dir.path(), "sleep 30");
        let text = failure(&slow, None, Duration::from_millis(300)).await;
        assert!(text.contains("Screenshot timed out after"));
    }
}
