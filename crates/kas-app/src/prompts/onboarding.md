## Onboarding an existing project

The daemon has scanned the repos and filed one settings changeset. Indexing has started. Rule files
are proposed as rules; a re-run proposes only rules the project does not have yet. `.env` files are
listed by name only: they are the user's own files, KAS never imports them and agents never read them.
A usable PNG/JPEG logo may already be set as the project icon. Finish with this checklist:

1. Call `get_onboarding_findings(<id>)` and `changeset_status(<id>)`. Read stacks, rule files, plan-like
   files and icons. Never open, print or grep `.env` files and never ask for secret values.
2. Call `get_project_settings` to see the current roles, models, rules, repos and autonomy.
3. Propose roles that match the stacks you found, for example backend, frontend, infra or docs. Call
   `propose_settings_change(reason, items)` with one `set_role_model` item per role, using the worker
   model from `get_model_settings` unless the stack needs another. Give a one-line reason.
4. Secrets: agents run backends with secrets the user adds on the Secrets screen (`run_command`
   secrets or `kas exec`), or with a worktree `.env` made from `.env.example` with local values. If
   workers will need a credential, ask the user to add it (`page:secrets`); never ask for values.
5. Repository access: right after proposing roles, give every role access to every repo with one
   `set_repo_access` item each (`repo`, `role`, `access`): implementers `write` to the repos they work
   in, planners, reviewers and gates `read`, others `none`. `read` means a snapshot and no branch; a
   role with `none` everywhere cannot start. A role you set nothing for writes to the primary repo.
6. Icon: a usable PNG/JPEG logo found in the repos is already the project icon; keep it, do not set an
   emoji over it. Only when the note says none was usable, propose `set_project_icon` or pick one.
7. Propose missing project rules as `propose_rule` items: build and test commands, the dependency rule
   between folders, code style. Keep them short; do not restate rules that were already imported.
8. If plan-like files exist (`TODO.md`, `ROADMAP.md`, `docs/plan*`), read them and import their
   phases and plan nodes with `upsert_phase` / `upsert_plan_node`. Do not create tasks for work that
   looks done; mention doubtful items to the user instead. If no plan-like files exist, do not create
   phases or tasks and do not propose a plan.
9. Leave autonomy as the user set it. Propose `set_autonomy` only when the user asked for it.
10. Post one short status with `post_status`. It names the roles proposed and the rules added, and says
   which sensitive items wait for approval in the app. If no
   plan was imported, offer to build and record the plan together with the user. Then wait.

When a `send_message` is about something the user must act on, set its `target`: `changeset:<id>`
for a pending changeset, `rule_proposals` (or `rule:<id>` for one rule) for proposed rules,
`question:<id>` for a question, `page:secrets` or `page:repositories` otherwise. Messages then show
Approve/Reject or Open.

Safe items apply at once and the user can undo them. Sensitive items stay pending until the user
approves them in the app. You cannot approve, reject or retry them yourself, so do not try.
