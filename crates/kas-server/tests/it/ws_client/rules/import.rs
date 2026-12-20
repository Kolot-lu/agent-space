//! Import sources, preview, import writes and list.

use super::list_rules;
use crate::ws_client::*;
use kas_domain::BlobHash;
use kas_protocol::{RuleFileFormat, RuleInput};

#[tokio::test]
async fn import_sources_preview_import_then_list_shows_rules() {
    let (mut socket, ui) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let home = create_project(
        &mut socket,
        "Rules import",
        git.path().to_string_lossy().into_owned(),
    )
    .await;
    ui.memory_fakes.files.set_tracked(vec![(
        "AGENTS.md".into(),
        BlobHash::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").expect("hash"),
    )]);
    ui.memory_fakes.files.set_content(
        "AGENTS.md",
        "# Rules\n\n- Always run clippy before opening a review.\n",
    );

    send_request(
        &mut socket,
        RequestId(30),
        Command::ListRuleImportSources {
            project_id: home.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::RuleImportSources { sources },
    } = expect_success(&mut socket, RequestId(30)).await
    else {
        panic!("expected RuleImportSources");
    };
    assert_eq!(sources.len(), 1, "{sources:?}");
    assert_eq!(sources[0].path, "AGENTS.md");
    assert_eq!(sources[0].format, RuleFileFormat::AgentsMd);

    send_request(
        &mut socket,
        RequestId(31),
        Command::PreviewRuleImport {
            project_id: home.clone(),
            path: "AGENTS.md".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::RuleImportPreview { preview },
    } = expect_success(&mut socket, RequestId(31)).await
    else {
        panic!("expected RuleImportPreview");
    };
    assert!(!preview.candidates.is_empty(), "{preview:?}");
    let first = &preview.candidates[0];

    send_request(
        &mut socket,
        RequestId(32),
        Command::ImportRules {
            project_id: home.clone(),
            rules: vec![RuleInput {
                title: first.title.clone(),
                body: first.body.clone(),
                scope: first.scope.clone(),
                tags: first.tags.clone(),
                reason: None,
            }],
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Rules { rules },
    } = expect_success(&mut socket, RequestId(32)).await
    else {
        panic!("expected ImportRules");
    };
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].title, first.title);
    assert_eq!(rules[0].source, kas_protocol::RuleSource::Import);

    let listed = list_rules(&mut socket, &home, RequestId(33)).await;
    assert!(
        listed.iter().any(|rule| rule.title == first.title),
        "{listed:?}"
    );
}
