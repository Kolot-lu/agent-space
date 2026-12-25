//! The project icon is the best-scored usable logo of all repos, not the primary repo's first.

use super::onboard_sheet;
use super::support::{Fx, empty_findings, fixture, seed_findings};
use kas_domain::{ChangeKind, IconFormat, IconFound, ItemStatus};

fn icon(path: &str, score: u8) -> IconFound {
    IconFound {
        path: path.into(),
        format: IconFormat::from_file_name(path).expect("format"),
        size: 12,
        score,
    }
}

fn seed_two_repo_icons(fx: &Fx) {
    for (root, rel) in [
        (&fx.path_a, "public/favicon.png"),
        (&fx.path_b, "public/apple-touch-icon.png"),
    ] {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("dir");
        std::fs::write(file, b"png-bytes").expect("write");
    }
    let mut first = empty_findings(&fx.path_a);
    first.icons = vec![icon("public/favicon.png", 65)];
    let mut second = empty_findings(&fx.path_b);
    second.icons = vec![icon("public/apple-touch-icon.png", 80)];
    fx.detector.insert(fx.path_a.clone(), first);
    fx.detector.insert(fx.path_b.clone(), second);
}

#[tokio::test]
async fn the_best_logo_of_any_repo_wins_over_a_weak_primary_repo_favicon() {
    let fx = fixture().await;
    seed_two_repo_icons(&fx);
    let sheet = onboard_sheet(&fx).await;
    let applied: Vec<String> = sheet
        .items()
        .iter()
        .filter(|item| matches!(item.status(), ItemStatus::Applied))
        .filter_map(|item| match item.kind() {
            ChangeKind::SetProjectIcon { relative, .. } => {
                Some(relative.to_string_lossy().into_owned())
            }
            _ => None,
        })
        .collect();
    assert_eq!(applied, ["public/apple-touch-icon.png"]);
}

#[tokio::test]
async fn the_note_says_when_no_usable_logo_was_found() {
    let fx = fixture().await;
    seed_findings(&fx, empty_findings(&fx.path_a));
    onboard_sheet(&fx).await;
    let note = fx.notes.recorded().last().cloned().expect("note").1;
    assert!(note.contains("no usable PNG/JPEG logo found in the repos"));
}
