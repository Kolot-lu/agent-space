#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::support::*;

#[tokio::test(flavor = "multi_thread")]
async fn secret_values_never_reach_the_archive_bytes() {
    let seeded = seed().await;
    let (_, path) = export(&seeded, all()).await;
    let out = tempfile::tempdir().expect("out");
    unzip(&path, out.path());
    let mut stack = vec![out.path().to_path_buf()];
    let mut seen_placeholder = false;
    while let Some(dir) = stack.pop() {
        for item in std::fs::read_dir(dir).expect("dir") {
            let item = item.expect("item").path();
            if item.is_dir() {
                stack.push(item);
                continue;
            }
            let text = String::from_utf8_lossy(&std::fs::read(&item).expect("read")).into_owned();
            assert!(!text.contains(LEAK), "value leaked into {}", item.display());
            seen_placeholder |= text.contains(r#"{"$secret":"API_TOKEN"}"#);
        }
    }
    assert!(seen_placeholder);
    let raw = std::fs::read(&path).expect("raw");
    assert!(!raw.windows(LEAK.len()).any(|w| w == LEAK.as_bytes()));
}
