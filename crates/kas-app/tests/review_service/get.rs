use super::*;

#[tokio::test]
async fn get_no_assignee_target() {
    let fx = fixture().await;
    let task = task_in_review(&fx, None).await;
    let review = fx.review.get(task.id()).await.expect("get");
    assert!(matches!(review.target, ReviewTarget::NoAssignee));
}
