//! A keychain password prompt left open at start: the providers list, doctor and the catalog
//! still answer, nothing piles up on the runtime, and the cards settle once it is answered.

use super::support::{API_KEY, PromptHandle};
use crate::common::{compose, compose_options, hello_and_welcome, spawn_router};
use kas_protocol::{Command, CommandOutput, Event, Outcome, RequestId, ServerMessage};
use kas_runtime::{FileVaultSecretStore, KeychainBundleStore, SecretStoreChain};
use kas_server::testing::{WsStream, connect, recv_server_timeout, send_request};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

/// How long a start may take on a busy machine; a start that waits for the prompt never ends.
const START_LIMIT: Duration = Duration::from_secs(180);
/// How long the daemon may take to answer while the prompt is open.
const ANSWER_LIMIT: Duration = Duration::from_secs(90);

/// Waits for responses to every id in `ids`, or panics after `limit`.
async fn responses(
    ws: &mut WsStream,
    ids: &BTreeSet<u32>,
    limit: Duration,
) -> BTreeMap<u32, Outcome> {
    let deadline = tokio::time::Instant::now() + limit;
    let mut got = BTreeMap::new();
    while got.len() < ids.len() {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match recv_server_timeout(ws, left).await {
            Some(ServerMessage::Response { id, outcome }) if ids.contains(&id.0) => {
                got.insert(id.0, outcome);
            }
            Some(_) => {}
            None => panic!(
                "no answer to {:?} within {limit:?}",
                ids.iter()
                    .filter(|id| !got.contains_key(id))
                    .collect::<Vec<_>>()
            ),
        }
    }
    got
}

/// Waits for a provider state push, or panics after `limit`.
async fn provider_push(ws: &mut WsStream, limit: Duration) {
    let deadline = tokio::time::Instant::now() + limit;
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match recv_server_timeout(ws, left).await {
            Some(ServerMessage::Event {
                event: Event::ProviderStateChanged { .. },
            }) => return,
            Some(_) => {}
            None => panic!("no provider state push within {limit:?}"),
        }
    }
}

fn statuses_of(outcome: &Outcome) -> Vec<kas_protocol::ProviderSetupStatus> {
    match outcome {
        Outcome::Success {
            output: CommandOutput::ProviderStatuses { statuses },
        } => statuses.clone(),
        other => panic!("expected provider statuses, got {other:?}"),
    }
}

/// Keychain with a vault key item and an API key stored before the vault, both behind a prompt.
fn prompting_keychain() -> PromptHandle {
    let keychain = PromptHandle::default();
    keychain
        .0
        .seed("vault", &format!("kas-vault-key:v1:{}", "ab".repeat(32)));
    keychain.0.seed("provider.claude.api_key", API_KEY);
    keychain
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn providers_answer_while_the_keychain_prompt_is_open() {
    let keychain = prompting_keychain();
    let data = tempfile::tempdir().expect("data");
    let dir = data.path().join("secrets");
    let bundle = KeychainBundleStore::new(keychain.clone(), &dir);
    let chain = SecretStoreChain::lazy(bundle, move || FileVaultSecretStore::open(&dir));
    let mut options = compose_options(&data, "token");
    options.secrets = Some(Arc::new(chain));
    // The prompt stays open until the test answers it, so a start that waited for it would never
    // end; the generous limit only covers a slow, busy machine.
    let composed = tokio::time::timeout(START_LIMIT, compose(options))
        .await
        .expect("start does not wait for the prompt")
        .expect("compose");
    let (router, listener) = composed.into_router_and_listener();
    let addr = spawn_router(listener, router);
    let mut ws = connect(&format!("ws://{addr}/ui")).await;
    hello_and_welcome(&mut ws, "token").await;

    // More requests than runtime workers: none may hold a worker while the prompt is open.
    for id in 1..=8 {
        send_request(&mut ws, RequestId(id), Command::ProviderStatuses).await;
    }
    send_request(&mut ws, RequestId(20), Command::Doctor).await;
    send_request(&mut ws, RequestId(21), Command::ListProviders).await;
    let ids: BTreeSet<u32> = (1..=8).chain([20, 21]).collect();
    let answered = responses(&mut ws, &ids, ANSWER_LIMIT).await;
    for id in 1..=8 {
        assert!(
            !statuses_of(&answered[&id]).is_empty(),
            "every provider listed"
        );
    }
    assert!(matches!(
        answered[&20],
        Outcome::Success {
            output: CommandOutput::Doctor { .. }
        }
    ));
    assert_eq!(keychain.0.prompts(), ["vault"], "prompt still open");

    keychain.0.answer();
    provider_push(&mut ws, ANSWER_LIMIT).await;
    send_request(&mut ws, RequestId(30), Command::ProviderStatuses).await;
    let retry = responses(&mut ws, &BTreeSet::from([30]), ANSWER_LIMIT).await;
    let settled = statuses_of(&retry[&30]);
    assert!(
        settled.iter().all(|status| !status.checking),
        "no card still checking: {settled:?}"
    );

    let reads = keychain.0.reads();
    let distinct: BTreeSet<&String> = reads.iter().collect();
    assert_eq!(
        distinct.len(),
        reads.len(),
        "each item read once: {reads:?}"
    );
    assert_eq!(
        keychain.0.prompts(),
        ["vault"],
        "one start asks for the password once; the key stored before the vault is not read"
    );
}
