//! Long mail, questions, answers and task descriptions reach the other side unchanged.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::{Fixture, fixture};
use crate::common::http::{call_coord_tool, call_worker_tool};
use crate::common::questions::filed_id;

/// A long text with no character that JSON would escape.
fn long(tag: &str, chars: usize) -> String {
    let mut text = format!("{tag} start ");
    text.push_str(&"word ".repeat(chars / 5));
    text.truncate(chars - tag.len() - 4);
    text.push_str(" end");
    text.push_str(tag);
    text
}

fn id_after(text: &str, marker: &str) -> String {
    text.split(marker)
        .nth(1)
        .and_then(|rest| {
            rest.split(|ch: char| !ch.is_ascii_hexdigit() && ch != '-')
                .next()
        })
        .expect("id")
        .to_owned()
}

async fn inbox(fx: &Fixture, args: &str) -> String {
    call_coord_tool(fx, "read_inbox", args).await
}

#[tokio::test]
async fn question_and_answer_arrive_whole() {
    let fx = fixture("kas-mcp-full-question").await;
    let question = long("question", 2000);
    let context = long("context", 3000);
    let asked = call_worker_tool(
        &fx,
        "ask_coordinator",
        &format!(r#"{{"question":"{question}","context":"{context}"}}"#),
    )
    .await;
    let id = filed_id(&asked);

    let delivered = inbox(&fx, "{}").await;
    assert!(delivered.contains(&question), "{delivered}");
    assert!(delivered.contains(&context), "{delivered}");

    let listed = call_coord_tool(&fx, "list_questions", "{}").await;
    let hint = format!("list_questions id={id}");
    assert!(listed.contains(&hint), "{listed}");
    let one = call_coord_tool(&fx, "list_questions", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(one.contains(&question) && one.contains(&context), "{one}");

    let answer = long("answer", 3000);
    let args = format!(r#"{{"id":"{id}","answer":"{answer}"}}"#);
    call_coord_tool(&fx, "answer_question", &args).await;
    let mail = call_worker_tool(&fx, "read_inbox", "{}").await;
    assert!(mail.contains(&answer), "{mail}");
}

#[tokio::test]
async fn a_long_inbox_pages_and_any_message_reads_by_id() {
    let fx = fixture("kas-mcp-full-inbox").await;
    let notes: Vec<String> = (0..7).map(|n| long(&format!("note{n}"), 3000)).collect();
    for note in &notes {
        let args = format!(r#"{{"note":"{note}"}}"#);
        call_worker_tool(&fx, "report_progress", &args).await;
    }

    let first = inbox(&fx, "{}").await;
    assert!(first.contains(&notes[0]), "{first}");
    assert!(!first.contains(&notes[6]), "{first}");
    assert!(first.contains("more message(s) not shown"), "{first}");
    let after = id_after(&first, "after=");
    let second = inbox(&fx, &format!(r#"{{"after":"{after}"}}"#)).await;
    assert!(second.contains(&notes[6]), "{second}");
    assert!(!second.contains("not shown"), "{second}");

    let id = id_after(&first, "id=");
    let one = inbox(&fx, &format!(r#"{{"id":"{id}","unread_only":true}}"#)).await;
    assert!(one.contains(&notes[0]), "{one}");

    let timeline = call_coord_tool(&fx, "list_messages", "{}").await;
    let hint = format!("list_messages id={id}");
    assert!(timeline.contains(&hint), "{timeline}");
    let one = call_coord_tool(&fx, "list_messages", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(one.contains(&notes[0]), "{one}");
}

#[tokio::test]
async fn the_assignee_reads_the_whole_description_of_each_task() {
    let fx = fixture("kas-mcp-full-task").await;
    let descriptions = [long("first", 3000), long("second", 12_000)];
    let mut ids = Vec::new();
    for description in &descriptions {
        let args = format!(r#"{{"title":"Task","role":"core","description":"{description}"}}"#);
        let created = call_coord_tool(&fx, "create_task", &args).await;
        let id = id_after(&created, "id=");
        let assign = format!(r#"{{"task":"{id}","agent":"{}"}}"#, fx.worker_id);
        call_coord_tool(&fx, "assign_task", &assign).await;
        ids.push(id);
    }

    let mine = call_worker_tool(&fx, "get_my_task", "{}").await;
    for (id, description) in ids.iter().zip(&descriptions) {
        assert!(mine.contains(description), "{mine}");
        let args = format!(r#"{{"task_id":"{id}"}}"#);
        let pack = call_worker_tool(&fx, "get_task_context", &args).await;
        assert!(pack.contains(description), "{pack}");
    }
}
