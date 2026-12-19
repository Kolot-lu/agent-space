use super::*;

const PNG_BYTES: &[u8] = b"png-bytes";
const PNG_BASE64: &str = "cG5nLWJ5dGVz";

async fn add_png(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
) -> kas_protocol::AttachmentDto {
    send_request(
        ws,
        RequestId(40),
        Command::AddAttachment {
            project,
            name: "shot.png".into(),
            mime: Some("image/png".into()),
            data_base64: kas_protocol::SensitiveString::new(PNG_BASE64),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Attachment { attachment },
    } = expect_success(ws, RequestId(40)).await
    else {
        panic!("expected Attachment");
    };
    attachment
}

#[tokio::test]
async fn add_attachment_bytes_and_reject_bad_base64() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secret").await;
    let attachment = add_png(&mut ws, agent.project_id.clone()).await;
    assert_eq!(attachment.name, "shot.png");
    assert_eq!(attachment.mime, "image/png");
    assert_eq!(attachment.kind, kas_protocol::AttachmentKind::Image);
    assert_eq!(attachment.size, PNG_BYTES.len() as u64);

    send_request(
        &mut ws,
        RequestId(41),
        Command::AddAttachment {
            project: agent.project_id,
            name: "bad.png".into(),
            mime: Some("image/png".into()),
            data_base64: kas_protocol::SensitiveString::new("!!!"),
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success_or_fail(&mut ws, RequestId(41)).await else {
        panic!("expected bad base64 failure");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(error.message, "Attachment data is not valid base64");
}

#[tokio::test]
async fn add_from_path_list_skips_unknown_and_preview_rules() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secret").await;
    let attachment = add_png(&mut ws, agent.project_id.clone()).await;
    let file = tempfile::NamedTempFile::new().expect("temp file");
    std::fs::write(file.path(), b"dropped-text").expect("write");
    send_request(
        &mut ws,
        RequestId(42),
        Command::AddAttachmentFromPath {
            project: agent.project_id,
            path: file.path().to_string_lossy().into_owned(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Attachment {
            attachment: from_path,
        },
    } = expect_success(&mut ws, RequestId(42)).await
    else {
        panic!("expected path Attachment");
    };
    assert_eq!(
        from_path.name,
        file.path().file_name().unwrap().to_string_lossy()
    );

    send_request(
        &mut ws,
        RequestId(43),
        Command::GetAttachments {
            ids: vec![
                attachment.id.clone(),
                kas_protocol::AttachmentId::new("00000000-0000-7000-8000-000000000099"),
            ],
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Attachments { attachments },
    } = expect_success(&mut ws, RequestId(43)).await
    else {
        panic!("expected Attachments");
    };
    assert_eq!(attachments.len(), 1);
    assert_eq!(attachments[0].id, attachment.id);

    send_request(
        &mut ws,
        RequestId(44),
        Command::GetAttachmentContent {
            id: attachment.id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::AttachmentContent { mime, data_base64 },
    } = expect_success(&mut ws, RequestId(44)).await
    else {
        panic!("expected image bytes");
    };
    assert_eq!(mime, "image/png");
    assert_eq!(data_base64, PNG_BASE64);

    send_request(
        &mut ws,
        RequestId(45),
        Command::GetAttachmentContent { id: from_path.id },
    )
    .await;
    let Outcome::Failure { error } = expect_success_or_fail(&mut ws, RequestId(45)).await else {
        panic!("expected text preview failure");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(error.message, "Preview is only available for images");
}

#[tokio::test]
async fn send_input_records_attachment_and_prompts_session() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("secret").await;
    let attachment = add_png(&mut ws, agent.project_id.clone()).await;
    send_request(
        &mut ws,
        RequestId(51),
        Command::SendInput {
            agent: agent.id.clone(),
            text: "see file".into(),
            attachments: vec![attachment.id.clone()],
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(51)).await
    else {
        panic!("expected SendInput Done");
    };
    let recorded = user_message_attachments(&mut ws, &agent.id, "see file").await;
    assert_eq!(recorded, Some(vec![attachment.id.clone()]));
    let domain_id = parse_domain_agent_id(&agent.id);
    let session = harness
        .connector
        .session(domain_id)
        .expect("live fake session");
    let prompt = session.record().prompt_inputs.last().cloned();
    assert!(
        prompt.as_ref().is_some_and(|input| input
            .attachments
            .iter()
            .any(|item| item.id.to_string() == attachment.id.as_str())),
        "fake session prompt must carry the attachment"
    );
}

async fn user_message_attachments(
    ws: &mut kas_server::testing::WsStream,
    agent: &kas_protocol::AgentId,
    text: &str,
) -> Option<Vec<kas_protocol::AttachmentId>> {
    send_request(
        ws,
        RequestId(52),
        Command::TailEvents {
            agent: agent.clone(),
            after_seq: 0,
            limit: 50,
        },
    )
    .await;
    match expect_success(ws, RequestId(52)).await {
        Outcome::Success {
            output: CommandOutput::AgentEvents { events },
        } => events.into_iter().find_map(|event| match event.kind {
            kas_protocol::AgentEventKind::UserMessage {
                text: body,
                attachments,
            } if body == text => Some(attachments),
            _ => None,
        }),
        _ => panic!("expected AgentEvents"),
    }
}

async fn expect_success_or_fail(ws: &mut kas_server::testing::WsStream, id: RequestId) -> Outcome {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response { id: got, outcome } if got == id => return outcome,
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame while waiting for {id:?}: {other:?}"),
        }
    }
}
