//! Export → wipe → import gives the same rows, with and without the optional sections.

use crate::harness::*;
use crate::support::PROJECT;
use kas_app::ports::SearchIndex;
use kas_app::ports::WriteMode;
use kas_app::{AgentRepo, ArchiveOptions, QuestionRepo};
use kas_domain::{AgentId, AnswerSource, NewQuestion, Question, QuestionAnswer, QuestionId};
use time::OffsetDateTime;
use uuid::Uuid;

async fn round_trip(options: ArchiveOptions) {
    let Exported {
        seeded,
        before,
        manifest,
        out,
        ..
    } = exported(options).await;
    wipe(&seeded).await;
    assert_eq!(dump(&seeded, &uid(PROJECT))["tasks"].len(), 0);
    let blob = db_path(&seeded)
        .parent()
        .unwrap()
        .join("projects")
        .join(uid(PROJECT));
    let _ = std::fs::remove_dir_all(&blob);
    let done = import(&seeded, out.path(), &manifest, WriteMode::Replace).await;
    assert_eq!(done.project.to_string(), uid(PROJECT));
    let after = dump(&seeded, &uid(PROJECT));
    assert_eq!(trim(before, options), trim(after, options));
    assert_eq!(done.repos.len(), 1);
    assert_eq!(done.repos[0].id.to_string(), uid(701));
    assert_eq!(done.repos[0].path, work_repo(&seeded));
    let index = seeded.store.search_index();
    if options.include_index {
        assert_eq!(
            index.coverage(project(), &model()).await.expect("coverage"),
            (1, 1)
        );
        let near = index
            .nearest(project(), &model(), &[1.0, 0.0, 0.5], &[], 1)
            .await
            .expect("nearest");
        assert_eq!(near, vec!["sym:one".to_owned()]);
    } else {
        assert_eq!(
            index
                .coverage(project(), &model())
                .await
                .expect("coverage")
                .0,
            0
        );
    }
    if options.include_attachments {
        let restored = blob
            .join("attachments")
            .join("a".repeat(64))
            .join("note.txt");
        assert_eq!(std::fs::read(restored).expect("blob"), b"hello");
    }
    let library = work_repo(&seeded)
        .join(".kas")
        .join("skills")
        .join("review");
    assert_eq!(
        std::fs::read(library.join("SKILL.md")).expect("skill"),
        b"# review"
    );
    assert!(library.join("refs").join("a.jsonl").is_file());
}

#[tokio::test(flavor = "multi_thread")]
async fn round_trip_with_every_section() {
    round_trip(crate::support::all()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn round_trip_core_only() {
    round_trip(ArchiveOptions::default()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn round_trip_history_without_index_or_attachments() {
    round_trip(ArchiveOptions {
        include_history: true,
        include_index: false,
        include_attachments: false,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn removed_agent_and_its_namesake_survive_a_round_trip() {
    let seeded = crate::support::seed().await;
    let skills = seed_rich(&seeded).await;
    let agents = seeded.store.agents();
    let id = |n| AgentId::from_uuid(Uuid::from_u128(n));
    let mut old = crate::common::sample_worker(id(801), project(), "carol");
    old.remove(OffsetDateTime::UNIX_EPOCH).expect("remove");
    agents.save(&old).await.expect("removed agent");
    agents
        .save(&crate::common::sample_worker(id(802), project(), "carol"))
        .await
        .expect("namesake");
    let at = OffsetDateTime::UNIX_EPOCH;
    let question_id = QuestionId::from_uuid(Uuid::from_u128(803));
    let mut question = Question::new(
        question_id,
        NewQuestion {
            project: project(),
            task: None,
            asker: id(801),
            text: "which branch?".into(),
            context: None,
            blocking: false,
        },
        at,
    )
    .expect("question");
    let answer = QuestionAnswer::new("main".into(), AnswerSource::User, at).expect("answer");
    question.answer(answer, at).expect("answered");
    let questions = seeded.store.questions();
    QuestionRepo::save(&questions, &question)
        .await
        .expect("saved question");
    let (manifest, out) = export_unpacked(&seeded, Some(&skills), crate::support::all()).await;
    wipe(&seeded).await;

    import(&seeded, out.path(), &manifest, WriteMode::Replace).await;

    let all = agents.list_all_by_project(project()).await.expect("all");
    let present = agents.list_by_project(project()).await.expect("present");
    let carols = |list: &[kas_domain::Agent]| {
        list.iter()
            .filter(|agent| agent.name().as_str() == "carol")
            .count()
    };
    assert_eq!((carols(&all), carols(&present)), (2, 1));
    let asked = QuestionRepo::get(&questions, question_id)
        .await
        .expect("get")
        .expect("imported question");
    assert!(asked.ask_of(id(801)).is_some());
}
