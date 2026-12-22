//! Issue import and closing issues when their task is done.

use super::context::{Ctx, MappedRepo};
use super::persist::LinkSeed;
use super::quote::{issue_description, spec_of, title_from};
use super::service::ForgeService;
use crate::AppResult;
use crate::ports::ForgeIssue;
use kas_domain::{ForgeLink, ForgeLinkKind, PrState, RoleName, Task, TaskStatus};

impl ForgeService {
    /// Turns open labelled issues without a link into Todo tasks (one coordinator note per
    /// cycle) and notices issues that were closed on the forge.
    pub(super) async fn import_issues(&self, ctx: &Ctx) -> AppResult<()> {
        let Some(label) = ctx.settings.import_label() else {
            return Ok(());
        };
        let mut imported = Vec::new();
        for repo in &ctx.repos {
            let issues = ctx
                .client
                .list_issues(&ctx.auth, &repo.slug, label, None)
                .await?;
            for issue in issues.iter().filter(|item| item.state == PrState::Open) {
                let known = self
                    .links
                    .find_issue(ctx.id(), repo.repo, issue.number)
                    .await?;
                if known.is_none() {
                    self.import_one(ctx, repo, issue).await?;
                    imported.push(format!("#{} {}", issue.number, issue.title));
                }
            }
            self.notice_closed(ctx, repo, &issues).await?;
        }
        if !imported.is_empty() {
            let body = format!(
                "Imported {} forge issue(s) as Todo tasks: {}.",
                imported.len(),
                imported.join("; ")
            );
            self.tell(ctx, &body).await?;
        }
        Ok(())
    }

    async fn import_one(&self, ctx: &Ctx, repo: &MappedRepo, issue: &ForgeIssue) -> AppResult<()> {
        let title = title_from("", &ctx.scrub(&issue.title), 200)?;
        let body = ctx.scrub(&issue.body);
        let spec = spec_of(issue_description(issue.number, &issue.url, &body));
        let role = self.default_role(ctx, repo).await?;
        let task = self.tasks.create(ctx.id(), title, spec, role).await?;
        let seed = LinkSeed {
            task: task.id(),
            repo: repo.repo,
            kind: ForgeLinkKind::Issue,
            number: issue.number,
            url: issue.url.clone(),
        };
        self.create_link(ctx.id(), seed).await?;
        Ok(())
    }

    /// Role for imported work: the repo's first role, else any worker's role, else `core`.
    pub(super) async fn default_role(&self, ctx: &Ctx, repo: &MappedRepo) -> AppResult<RoleName> {
        if let Some(role) = repo.roles.first() {
            return Ok(role.clone());
        }
        let agents = self.deps.agents.list_by_project(ctx.id()).await?;
        let worker = agents
            .iter()
            .find(|agent| agent.kind() != kas_domain::AgentKind::Coordinator);
        match worker {
            Some(agent) => Ok(agent.role().clone()),
            None => Ok(RoleName::new("core")?),
        }
    }

    async fn notice_closed(
        &self,
        ctx: &Ctx,
        repo: &MappedRepo,
        open: &[ForgeIssue],
    ) -> AppResult<()> {
        for link in self.links.list_project(ctx.id()).await? {
            let gone = link.repo() == repo.repo
                && matches!(link.kind(), ForgeLinkKind::Issue)
                && link.state() == PrState::Open
                && !open.iter().any(|item| item.number == link.number());
            if !gone {
                continue;
            }
            let task = self.deps.tasks.get(link.task()).await?;
            self.update_link(&link, |fields| fields.state = PrState::Closed)
                .await?;
            if let Some(task) = task.filter(|item| *item.status() != TaskStatus::Done) {
                let body = format!(
                    "Issue #{} was closed on the forge. Task \"{}\" is still open and was not cancelled.",
                    link.number(),
                    task.title().as_str()
                );
                self.tell(ctx, &body).await?;
            }
        }
        Ok(())
    }

    /// Closes the forge issue of every task that became Done, linking its pull requests.
    pub(super) async fn close_finished_issues(&self, ctx: &Ctx) -> AppResult<()> {
        let links = self.links.list_project(ctx.id()).await?;
        for link in links.iter().filter(|item| is_open_issue(item)) {
            let Some(task) = self.deps.tasks.get(link.task()).await? else {
                continue;
            };
            let Some(repo) = ctx.mapped(link.repo()) else {
                continue;
            };
            if *task.status() != TaskStatus::Done {
                continue;
            }
            let comment = done_comment(&task, &links);
            ctx.client
                .close_issue(&ctx.auth, &repo.slug, link.number(), &comment)
                .await?;
            self.update_link(link, |fields| fields.state = PrState::Closed)
                .await?;
        }
        Ok(())
    }
}

fn is_open_issue(link: &ForgeLink) -> bool {
    matches!(link.kind(), ForgeLinkKind::Issue) && link.state() == PrState::Open
}

fn done_comment(task: &Task, links: &[ForgeLink]) -> String {
    let prs: Vec<String> = links
        .iter()
        .filter(|item| item.task() == task.id())
        .filter(|item| matches!(item.kind(), ForgeLinkKind::PullRequest { .. }))
        .map(|item| item.url().to_owned())
        .collect();
    if prs.is_empty() {
        "Done in Kolot Agent Space.".to_owned()
    } else {
        format!(
            "Done in Kolot Agent Space. Pull request: {}",
            prs.join(", ")
        )
    }
}
