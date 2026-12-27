//! Wire-format tests: question commands, DTOs and outputs.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn question_command_shapes() {
    let list = ClientMessage::Request {
        id: RequestId(31),
        command: Command::ListQuestions {
            project: ProjectId::new("p1"),
            open_only: true,
            limit: 10,
        },
    };
    assert_wire(
        &list,
        json!({
            "type": "request",
            "id": 31,
            "command": {
                "type": "list_questions",
                "project": "p1",
                "open_only": true,
                "limit": 10
            }
        }),
    );
    let answer = ClientMessage::Request {
        id: RequestId(32),
        command: Command::AnswerQuestion {
            id: QuestionId::new("q1"),
            answer: "yes".into(),
            chosen: Some(vec![1]),
            save_as: Some(SaveAsDto::Fact),
        },
    };
    assert_wire(
        &answer,
        json!({
            "type": "request",
            "id": 32,
            "command": {
                "type": "answer_question",
                "id": "q1",
                "answer": "yes",
                "chosen": [1],
                "save_as": "fact"
            }
        }),
    );
}

#[test]
fn question_output_shape() {
    let question = QuestionDto {
        id: QuestionId::new("q1"),
        project: ProjectId::new("p1"),
        task: None,
        asker: AgentId::new("a1"),
        text: "Where?".into(),
        context: None,
        blocking: false,
        status: QuestionStatusDto::Answered,
        answer: Some(QuestionAnswerDto {
            text: "Here.".into(),
            chosen: None,
            own_text: None,
            source: AnswerSourceDto::User,
            at: UnixMillis(3),
        }),
        inbox_message: Some(MessageId::new("m1")),
        escalate_note: None,
        created_at: UnixMillis(1),
        updated_at: UnixMillis(3),
        answered_at: Some(UnixMillis(3)),
        escalated_at: None,
        options: None,
        multiple: None,
        group: None,
        position: None,
        waiting: None,
    };
    let payload = sample_question_json();
    assert_wire(
        &CommandOutput::Question {
            question: question.clone(),
        },
        json!({
            "type": "question",
            "question": payload
        }),
    );
    assert_wire(
        &CommandOutput::Questions {
            questions: vec![question],
        },
        json!({
            "type": "questions",
            "questions": [sample_question_json()]
        }),
    );
}

fn sample_question_json() -> serde_json::Value {
    json!({
        "id": "q1",
        "project": "p1",
        "task": null,
        "asker": "a1",
        "text": "Where?",
        "context": null,
        "blocking": false,
        "status": "answered",
        "answer": {
            "text": "Here.",
            "source": { "type": "user" },
            "at": 3
        },
        "inbox_message": "m1",
        "escalate_note": null,
        "created_at": 1,
        "updated_at": 3,
        "answered_at": 3,
        "escalated_at": null
    })
}
