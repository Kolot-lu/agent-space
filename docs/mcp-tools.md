# MCP tool reference

<!-- Generated from the live tool list. Do not edit by hand. -->

Kolot Agent Space exposes its coordination features as [MCP](https://modelcontextprotocol.io) tools.
Agents started by Kolot Agent Space get them automatically: the daemon serves MCP over streamable HTTP at
`/mcp`, registers the endpoint with each agent it starts and gives every agent its own bearer token.
External AI apps use the same endpoint and the same tools.

There are two toolsets. The **coordinator** toolset is for the agent that plans work, assigns tasks and
reviews results. The **worker** toolset is for agents that do a task. Both share the common tools
(messaging, memory, rules, commands, secrets, storage). A tool that is not in your toolset is not listed
for you, and coordinator tools reject worker tokens.

Tools answer with short text. Parameters marked *required* must be sent; the rest are optional.
Tools that are declared but not implemented yet are left out of this reference.

Coordinator toolset: 125 tools. Worker toolset: 46 tools.

## Areas

- [Session and messaging](#session-and-messaging)
- [Worker task flow](#worker-task-flow)
- [Tasks](#tasks)
- [Plan](#plan)
- [Agents and models](#agents-and-models)
- [Questions and permissions](#questions-and-permissions)
- [Memory](#memory)
- [Rules](#rules)
- [Merge queue and review](#merge-queue-and-review)
- [Checkpoints](#checkpoints)
- [Commands](#commands)
- [Storage and attachments](#storage-and-attachments)
- [Secrets](#secrets)
- [Project and settings](#project-and-settings)
- [Feed, usage and statistics](#feed-usage-and-statistics)
- [Preview](#preview)

## Session and messaging

Identify the caller, list agents, exchange messages and load skills.

### get_skill

Roles: coordinator, worker.

Load an assigned skill by name (body and file list)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | string | yes | Skill name. |

### list_agents

Roles: coordinator, worker.

List agents in the project (status, role, tokens)

No parameters.

### read_inbox

Roles: coordinator, worker.

Read the caller's mailbox inbox with full bodies. A long inbox is paged: pass after=<message id> for the next messages, or id=<message id> for one message.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `after` | string | no | Continue a long inbox after this message id. |
| `id` | string | no | Return only this message of yours, in full. |
| `unread_only` | boolean | no | When true, only unread messages. |

### send_message

Roles: coordinator, worker.

Send a mailbox message (to, kind, subject, body). Optional attachments is a list of attachment ids in this project. Optional target names what the message is about (changeset:<id>, rule:<id>, rule_proposals, question:<id>, page:secrets, page:repositories) so the user gets Approve/Reject or Open on it; set it whenever the message asks the user to review a changeset, rules or a question.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `attachments` | array of string | no | Attachment ids in this project to forward with the message. |
| `body` | string | yes | Body text. |
| `kind` | string | yes | Message kind: question, answer, handoff, `contract_changed`, note. |
| `subject` | string | yes | Subject line. |
| `target` | string | no | What the message is about, so the user can act on it from the message: `changeset:<id>`, `rule:<id>`, `rule_proposals`, `question:<id>`, `page:secrets` or `page:repositories`. Ids must belong to this project. |
| `to` | string | yes | Recipient: agent uuid, `agent:<uuid>`, `role:<name>`, or `broadcast`. |

### whoami

Roles: coordinator, worker.

Return caller agent id and toolset from the bearer token

No parameters.

## Worker task flow

What a worker uses to read its task, report progress, ask questions and finish.

### ask_coordinator

Roles: worker.

Ask the coordinator a question. The same text as an open question joins it. An earlier answer of the user is information, not permission for a new action.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `blocking` | boolean | no | When true, wait for the answer before the tool returns. |
| `context` | string | no | Optional extra context. |
| `question` | string | yes | Question text. |

### complete_task

Roles: worker.

Complete your current task (or `task`) and report to the coordinator

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `blockers` | string | no | Optional blockers (informational). |
| `files_changed` | array of string | no | Optional files changed (informational). |
| `learnings` | array of string | no | Optional learnings (informational). |
| `summary` | string | yes | Summary of the work done. |
| `task` | string | no | Task id to complete. Defaults to your current task. |

### get_my_settings

Roles: worker.

Get this worker's role, model, rule titles and secret names

No parameters.

### get_my_task

Roles: worker.

Get the tasks assigned to the calling worker, with descriptions

No parameters.

### report_progress

Roles: worker.

Report progress on your current task (or `task`): sends a note to the coordinator and starts a todo task

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `note` | string | yes | Progress note text. |
| `task` | string | no | Task id the note is about. Defaults to your current task. |

### submit_review

Roles: worker.

Submit a review verdict, summary and findings for the running review

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `findings` | array | no | Findings. |
| `summary` | string | yes | Summary of the review. |
| `verdict` | string | yes | Verdict: `approve` or `request_changes`. |

### withdraw_question

Roles: coordinator, worker.

Stop waiting for a question you asked; if nobody else waits it is cancelled. join=<id of an open question that asks the same> gets you its answer instead.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Question you no longer wait for. |
| `join` | string | no | Open question to wait for instead, because it asks the same. |

## Tasks

Read, create, assign and follow tasks; detect overlapping work.

### add_task_decision

Roles: coordinator.

Add a decision to a task that is not done: something settled after it was written, such as the approved plan or a change to it. It is part of the task's context and review, and the assignee is told.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `task` | string | yes | Task id, or its first 8 characters or more. |
| `text` | string | yes | What was decided (1..=1000 characters). |

### assign_task

Roles: coordinator.

Assign a task to an agent (or clear assignee)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | no | Agent id to assign, or empty/omit to clear. |
| `task` | string | yes | Task id, or its first 8 characters or more. |

### create_task

Roles: coordinator.

Create a task (title, role, description?, phase?, nodes?, estimate?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `description` | string | no | Optional free-form description. |
| `estimate` | any | no | Optional size (`s`/`m`/`l`) or hours. |
| `nodes` | array of string | no | Optional plan node ids. |
| `phase` | string | no | Optional phase id (full uuid or unique short prefix). |
| `role` | string | yes | Role that should own the work. |
| `title` | string | yes | Task title. |

### edit_task

Roles: coordinator.

Change the title and/or description of a task that is not done. A field that is left out stays. The assignee is told what changed.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `description` | string | no | New description; left out, the description stays. |
| `task` | string | yes | Task id, or its first 8 characters or more. |
| `title` | string | no | New title; left out, the title stays. |

### get_overlaps

Roles: coordinator.

List overlapping active tasks and the shared paths

No parameters.

### get_task

Roles: coordinator, worker.

Read one task of the project: title, status, role, assignee, phase, links, decisions and description. Any task, not only your own; no messages or diffs.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `task` | string | yes | Task id, in full or its first 8 characters or more. |

### get_task_review

Roles: coordinator.

Get a short review summary for a task (branch, files, conflicts)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `task` | string | yes | Task id, or its first 8 characters or more. |

### link_tasks

Roles: coordinator.

Link two tasks: task needs other, belongs with other, or is a follow_up_of other. remove=true takes the link away. The links are information and do not stop an agent from starting.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `kind` | string | yes | `needs`, `with` or `follow_up_of`. |
| `other` | string | yes | The task it points to, the same way. |
| `remove` | boolean | no | Removes the link instead of adding it. |
| `task` | string | yes | Task id the link reads from, or its first 8 characters or more. |

### list_tasks

Roles: coordinator, worker.

List tasks: open ones by default, 30 a page. Filters: status (open, all, todo, in_progress, review, done, blocked, cancelled), phase (id or name), role, assignee (name, id or none), text (in title or description). limit up to 100; after=<id> gives the next page. The short ids work in every tool that takes a task.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `after` | string | no | The id the previous page ended with. |
| `assignee` | string | no | Agent name or id, or `none` for tasks nobody has. |
| `limit` | integer | no | Tasks per page: 30 by default, at most 100. |
| `phase` | string | no | Phase id or name. |
| `role` | string | no | Role name. |
| `status` | string | no | `open` (the default), `all`, or one status. |
| `text` | string | no | Words to find in the title or description. |

### remove_task_decision

Roles: coordinator.

Remove a task's decision by its number; the later ones move up

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `number` | integer | yes | The decision's number, as `get_task` shows it. |
| `task` | string | yes | Task id, or its first 8 characters or more. |

### update_task

Roles: coordinator.

Update a task with a workflow command (start, submit_for_review, approve, request_changes, block, unblock, cancel, reopen). approve merges the handed-in commit into the default branch of each repository; close_without_merge=true closes it without a merge. request_changes requires comment. cancel gives up a task that is not done (comment: the reason), so nothing of it is merged; reopen brings it back as todo without assignee.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `close_without_merge` | boolean | no | With `approve`: mark the task done without merging its branch. |
| `command` | string | yes | Workflow command: start, `submit_for_review`, approve, `request_changes`, block, unblock, cancel, reopen. |
| `comment` | string | no | Required when `command` is `request_changes` (1..=4000 characters after trim). With `cancel`, the optional reason (up to 500 characters). |
| `task` | string | yes | Task id, or its first 8 characters or more. |

## Plan

Read and edit the project plan.

### delete_phase

Roles: coordinator.

Delete a phase (reassign_to? moves its tasks)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Phase id. |
| `reassign_to` | string | no | Phase that receives this phase's tasks. |

### delete_plan_node

Roles: coordinator.

Delete a plan node (cascade? deletes the subtree)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `cascade` | boolean | no | When true, delete the subtree. |
| `id` | string | yes | Plan node id. |

### get_phase

Roles: coordinator, worker.

Get a phase by id (short prefix accepted when unique)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Phase id (full uuid or unique short prefix). |

### get_plan_node

Roles: coordinator, worker.

Get a plan node by id (short prefix accepted when unique)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Plan node id (full uuid or unique short prefix). |

### get_plan_overview

Roles: coordinator, worker.

Plan overview: indented tree, phases and product forecast (depth?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `depth` | integer | no | Maximum tree depth; root is 0. Omitted returns the whole tree. |

### get_progress

Roles: coordinator, worker.

Product and per-phase progress with P50/P85 forecast

No parameters.

### import_plan

Roles: coordinator.

Import an existing plan from .md files: phases, areas/modules, tasks with statuses, each keeping its source file:line, checked against the code map and git history. Flow: dry_run first (short preview + quality warnings) -> hints or outline if the preview looks wrong -> apply (one Safe changeset, undoable) -> reconcile_plan -> fix exceptions with the upsert tools. Never paste plan text; give file paths.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `dry_run` | boolean | no | Preview only: nothing is stored. |
| `files` | array of string | no | Plan files, repo-relative (`repo:path` in multi-repo projects). `.md`, `.markdown`, `.txt` only. The daemon reads them itself. |
| `hints` | object | no | Parse hints, to re-run a dry run when the preview looks wrong. |
| `hints.area_level` | integer | no | Heading level whose headings are top-level areas. |
| `hints.done_words` | array of string | no | Extra words that mean done. |
| `hints.ignore_files` | array of string | no | Files whose path contains one of these are skipped. |
| `hints.ignore_sections` | array of string | no | Headings containing one of these are skipped with their content. |
| `hints.module_level` | integer | no | Heading level whose headings are modules. |
| `hints.phase_level` | integer | no | Heading level (1-6) whose headings are phases. |
| `hints.phase_pattern` | string | no | Text (case-insensitive); headings containing it are phases. |
| `hints.todo_words` | array of string | no | Extra words that mean todo. |
| `outline` | any | no | A structure you built yourself instead of `files`: `{"phases":[{"number":1,"name":"..", "source":{"file":"docs/PLAN.md","line":3},"entries":[ENTRY]}],"entries":[ENTRY]}` where ENTRY = `{"title":"..","status":"todo\|in_progress\|done","text":"..","source":{"file":.., "line":..},"paths":[],"symbols":[],"keys":[],"children":[ENTRY]}`. An entry with children is a node, one without is a task. |

### link_nodes

Roles: coordinator.

Link two plan nodes (from, to, kind=depends_on|uses)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `from` | string | yes | Source node id. |
| `kind` | string | yes | Edge kind: `depends_on` or `uses`. |
| `to` | string | yes | Target node id. |

### reconcile_plan

Roles: coordinator.

Re-check imported plan items against the code map and git history. Returns only mismatches (marked done but looks missing, marked todo but looks done), at most 50. Optional scope: a plan node or phase id.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `scope` | string | no | A plan node or phase id (or its first characters); empty checks everything. |

### set_task_plan

Roles: coordinator.

Set a task's phase, nodes and estimate (omitted fields are cleared)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `estimate` | any | no | Size (`s`/`m`/`l`) or hours. Omit to clear. |
| `nodes` | array of string | no | Plan node ids. Omit or empty clears the links. |
| `phase` | string | no | Phase id, or omit to clear. |
| `task` | string | yes | Task id. |

### unlink_nodes

Roles: coordinator.

Unlink two plan nodes (from, to, kind=depends_on|uses)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `from` | string | yes | Source node id. |
| `kind` | string | yes | Edge kind: `depends_on` or `uses`. |
| `to` | string | yes | Target node id. |

### upsert_phase

Roles: coordinator.

Create or update a phase (id?, number?, name, goal?, exit_criteria?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `exit_criteria` | array of string | no | Optional exit criteria. |
| `goal` | string | no | Optional goal. |
| `id` | string | no | Existing phase id to update. Omitted creates a phase. |
| `name` | string | yes | Phase name. |
| `number` | integer | no | 1-based number. Omitted appends. |

### upsert_plan_node

Roles: coordinator.

Create or update a plan node (id?, parent?, kind, title, description?, stack?, paths?, decisions?, repo?, order?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `decisions` | array of string | no | Optional decision record ids. |
| `description` | string | no | Optional description. |
| `id` | string | no | Existing node id to update. Omitted creates a node. |
| `kind` | string | yes | Node kind: `product`, `area`, `module` or `feature`. |
| `order` | integer | no | Optional sibling order. Omitted appends. |
| `parent` | string | no | Parent node id. Required except for the product root. |
| `paths` | array of string | no | Optional paths. A `name:path` prefix selects that repo; otherwise the node repo, else primary. |
| `repo` | string | no | Optional repository id. |
| `stack` | array of string | no | Optional stack labels. |
| `title` | string | yes | Node title. |

## Agents and models

Start and manage agents, and choose their provider and model.

### get_agent_activity

Roles: coordinator.

Current agent activity: status, waiting-on, task, turn, last tool calls, running commands

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |

### get_agent_output

Roles: coordinator.

Last N agent timeline events as short text (default 50, max 500)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |
| `last_n` | integer | no | Last N timeline events (default 50, max 500). |

### get_model_settings

Roles: coordinator.

Get model settings: project defaults, role overrides and resolved model per role

No parameters.

### list_messages

Roles: coordinator.

List project mailbox messages, oldest of the newest `limit` first (default 50, max 500), bodies shortened. id=<message id> returns one message in full.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | no | Return only this message of the project, in full. |
| `limit` | integer | no | Maximum number of messages (default 50, max 500). |

### list_models

Roles: coordinator.

List models (provider?, refresh?) — read-only catalogue. Use these exact ids and efforts in set_role_model / set_project_models.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `provider` | string | no | Optional provider id; omit to list every known provider. |
| `refresh` | boolean | no | When true, refresh the catalog from the provider first. |

### list_providers

Roles: coordinator.

List providers (id, installed, signed in, version)

No parameters.

### pause_agent

Roles: coordinator.

Pause an agent

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |

### remove_agent

Roles: coordinator.

Remove a worker that is not working from the project; its history stays. With unsaved work or running commands nothing is removed and they are listed: only the user can remove such an agent, in the app

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |

### resume_agent

Roles: coordinator.

Resume a paused agent, or start a stopped or failed one again (it keeps its session and gets its waiting mail)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |

### resume_agent_now

Roles: coordinator.

Resume a waiting-limit agent now (skip the timer)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |

### send_input

Roles: coordinator.

Send input text to an agent

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |
| `text` | string | yes | Prompt text. |

### set_agent_model

Roles: coordinator.

Switch a worker's model and optional reasoning effort; works on running agents without a restart. Use ids from list_models

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Worker agent id (uuid). |
| `model` | string | yes | Model id from `list_models` for the agent's provider. |
| `reasoning_effort` | string | no | Reasoning effort that model lists in `list_models`; omit for the provider default. |

### set_permission_mode

Roles: coordinator.

Set a worker's permission mode (manual / accept_edits / auto); cannot exceed the coordinator's own mode

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Worker agent id (uuid). |
| `mode` | string | yes | Permission mode: manual, `accept_edits`, auto. |

### set_project_models

Roles: coordinator.

Set project model defaults (null clears back to global)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `defaults` | object | no | New project defaults, or null/omit to clear back to global. |
| `defaults.coordinator` | object | yes | Coordinator default model. |
| `defaults.worker` | object | yes | Worker default model. |

### set_role_model

Roles: coordinator.

Creates or changes a role's model. To create a role on the project's worker model, pass the provider and model shown as `resolved worker` by `get_model_settings`. Take model ids and efforts from `list_models`; leave reasoning_effort out when the model lists none. Pass remove: true (without provider/model) to clear a role override. `role` may list several roles separated by commas; the reply shows only those roles and their resolved model.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `model` | string | no | Model id from `list_models` (or that id without its `[...]` options); required unless `remove` is true. |
| `provider` | string | no | Provider id (required when setting a model). |
| `reasoning_effort` | string | no | Optional reasoning effort, one of the model's `efforts=[...]` in `list_models`. |
| `remove` | boolean | no | When true, remove the role override. Mutually exclusive with provider/model/effort. |
| `role` | string | yes | Role name. |

### sleep_agent

Roles: coordinator.

Close an idle agent's session to free memory; it keeps its history and wakes on the next message

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |

### spawn_agent

Roles: coordinator.

Spawn an agent (name, role, provider?, model?, reasoning_effort?, permissions?). Omit model to use settings defaults.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `kind` | string | no | Optional agent kind: worker (default) or coordinator. |
| `model` | string | no | Optional model id. When omitted, provider+model come from settings defaults. |
| `name` | string | yes | Agent name slug. |
| `permissions` | string | no | Optional permission mode: manual, `accept_edits`, auto. |
| `provider` | string | no | Provider id (required when `model` is set; otherwise resolved from settings). |
| `reasoning_effort` | string | no | Optional reasoning effort for the chosen model. |
| `role` | string | yes | Role slug. |

### stop_agent

Roles: coordinator.

Stop an agent

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |

## Questions and permissions

Ask the user, answer agent questions and permission requests.

### answer_permission

Roles: coordinator.

Answer a permission request (id, choice)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `choice` | string | yes | Option id to select. |
| `id` | string | yes | Permission request id (uuid). |

### answer_question

Roles: coordinator.

Answer a coordinator question

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `answer` | string | yes | Answer text. |
| `from_agent` | string | no | Agent name or id whose reply is being relayed. |
| `id` | string | yes | Question id. |
| `record` | string | no | Memory record id cited as the answer source. |
| `save_as` | string | no | Optional `fact`, `decision` or `rule`. |

### ask_user

Roles: coordinator.

Ask the user 1-4 questions only they can decide; one notification. Returns at once: all answers arrive together as one mailbox message, so go on with work that does not need them, and do not repeat the question in your text. Offer options and mark one recommended. An earlier answer returned here is information, not permission for a new action: for an approval set ask_again.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `questions` | array | yes | 1 to 4 questions. |

### escalate_question

Roles: coordinator.

Put a worker's question before the user, with options if you have them

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Question id. |
| `multiple` | boolean | no | Whether several options can be chosen. |
| `note` | string | no | Optional note for the user. |
| `options` | array | no | Up to 5 answers for the user to choose from. |

### list_permission_requests

Roles: coordinator.

List pending permission requests in the project

No parameters.

### list_questions

Roles: coordinator.

List coordinator questions (open only by default), text shortened. id=<question id> returns one in full.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | no | Return only this question, with its full text, context and answer. |
| `open_only` | boolean | no | When true (default), only open and escalated questions. |

## Memory

Search, read and write the project memory.

### get_code_map

Roles: coordinator, worker.

Ranked code-map signatures (repo?, path?, budget_tokens?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `budget_tokens` | integer | no | Token budget for the rendered slice; omitted uses the service default. |
| `path` | string | no | Optional repo-relative path prefix, or `name:path`. |
| `repo` | string | no | Optional repository name or id. |

### get_memory_record

Roles: coordinator, worker.

Get a memory record by id

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Memory record id (uuid). |

### get_module_summary

Roles: coordinator, worker.

Module summary text for a repo-relative path

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `path` | string | yes | Repo-relative folder path; empty string is the project overview. |

### get_project_overview

Roles: coordinator, worker.

Project overview, cached summary and top of the code map

No parameters.

### get_task_context

Roles: coordinator, worker.

Task context pack (task_id required for coordinator; worker defaults to own task)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `task_id` | string | no | Task id, or its first 8 characters or more. Required for the coordinator; workers default to their assigned task. |

### remember

Roles: coordinator, worker.

Remember a project fact (kind, title, body, tags?, links?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `body` | string | yes | Record body. |
| `kind` | string | yes | Record kind (`decision`, `contract`, `fact`, `known_issue`, `learning`, `rule`). |
| `links` | array | no | Optional links. |
| `tags` | array of string | no | Optional tags. |
| `title` | string | yes | Short title. |

### retire_memory

Roles: coordinator.

Retire a memory record

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `record_id` | string | yes | Active or proposed record id to withdraw (uuid). |

### search_memory

Roles: coordinator, worker.

Search project memory (query, kinds?, repo?, path?, limit?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `kinds` | array of string | no | Optional kind filter (`decision`, `contract`, `fact`, `known_issue`, `learning`, `rule`, `symbol`, `summary`, `plan`). |
| `limit` | integer | no | Hit limit; omitted uses the service default of 10. |
| `path` | string | no | Optional repo-relative path prefix, or `name:path`. |
| `query` | string | yes | Free-text query. |
| `repo` | string | no | Optional repository name or id. |

### supersede

Roles: coordinator.

Supersede a memory record with a new body

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `new_body` | string | yes | New body for the successor. |
| `record_id` | string | yes | Live record id to replace (uuid). |

## Rules

Project rules that agents follow.

### get_rules

Roles: coordinator, worker.

Active project rules (scope?, tags?). Worker default: current task

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `scope` | string | no | Optional scope text (`project`, `role:core`, `module:<id>`, `glob:<pattern>`). |
| `tags` | array of string | no | Optional tags; a rule must carry every listed tag. |

### list_rule_proposals

Roles: coordinator.

Proposed rules. Many proposals (>20): a summary of counts by source, scope and tag plus a few titles; read more with full=true (paged: offset, limit), a source/tag/scope filter, or ids. Prefer deciding in bulk with review_rule_proposals selectors

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `full` | boolean | no | One line per proposal instead of the summary (paged). |
| `ids` | array of string | no | Read these proposals (uuids) in full; skips the summary. |
| `limit` | integer | no | Lines of a full listing; default 50, at most 100. |
| `offset` | integer | no | First line of a full listing; default 0. |
| `scope` | string | no | Narrow to one exact scope. |
| `source` | string | no | Narrow to one source, as in the selectors. |
| `tag` | string | no | Narrow to one tag. |

### list_stale_rules

Roles: coordinator.

List possibly stale active rules

No parameters.

### propose_rule

Roles: coordinator, worker.

Propose a project rule (text, scope?, tags?, reason?). Waits for the user

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `reason` | string | no | Why the rule is proposed. |
| `scope` | string | no | Scope text; omitted means `project`. |
| `tags` | array of string | no | Optional tags. |
| `text` | string | yes | Full rule text. The title is the first sentence, at most 120 characters. |

### retire_rule

Roles: coordinator.

Retire a project rule

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Rule record id (uuid). |
| `reason` | string | no | Optional reason. |

### review_rule_proposals

Roles: coordinator.

Decide rule proposals when the user asks you to triage: you decide, not recommend. selectors=[{select:{source?: import|agent|coordinator|user, tag?, scope?, all?}, decision: approve|reject, reason?}] decide every matching proposal in one cheap call; decisions=[{rule_id, decision, reason?}] apply after the selectors and override them (reject all imported except these: one call). Answer: counts plus failures. One feed line per call, shown with your reason; the user can undo each rule in Rules. Use list_rule_proposals summary first, not 150 ids

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `decisions` | array | no | Decisions per rule id, applied after the selectors and overriding them. |
| `selectors` | array | no | Selector decisions, applied first, in order (a later one overrides an earlier one). |

## Merge queue and review

Queue finished work for merging, review it and sync with the forge.

### cancel_merge

Roles: coordinator.

Cancel a task's merge-queue entries (coordinator only)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `task` | string | yes | Task id, or its first 8 characters or more. |

### get_forge_status

Roles: coordinator.

Show pull requests and issues of the project: state, CI, blocked reason, open fix tasks

No parameters.

### get_merge_queue

Roles: coordinator, worker.

List merge-queue entries (workers see only their own tasks)

No parameters.

### get_review

Roles: coordinator.

Get the latest reviewer findings for a task

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `task` | string | yes | Task id. |

### retry_merge

Roles: coordinator.

Retry a blocked merge-queue entry (coordinator only)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `entry` | string | yes | Merge-queue entry id (uuid). |

### set_merge_checks

Roles: coordinator.

Set a repository's merge checks (coordinator only)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `checks` | array | yes | Replacement check list. |
| `repo` | string | yes | Repository id (uuid). |

### sync_forge_now

Roles: coordinator.

Sync pull requests, review threads and CI with the forge now (coordinator only)

No parameters.

## Checkpoints

Save, inspect and roll back task state.

### create_checkpoint

Roles: coordinator.

Create a checkpoint snapshot for a task worktree

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `label` | string | yes | Checkpoint label (1..=200 characters after trim). |
| `task` | string | yes | Task id, or its first 8 characters or more. |

### get_checkpoint_diff

Roles: coordinator.

Show files changed since a checkpoint (vs current worktree)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `number` | integer | yes | Checkpoint number. |
| `task` | string | yes | Task id, or its first 8 characters or more. |

### list_checkpoints

Roles: coordinator.

List checkpoints for a task (newest first; marks current)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `task` | string | yes | Task id, or its first 8 characters or more. |

### rollback_task

Roles: coordinator.

Roll a task worktree back to a checkpoint (takes a backup first)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `number` | integer | yes | Checkpoint number. |
| `task` | string | yes | Task id, or its first 8 characters or more. |

## Commands

Run project commands and read their output.

### cancel_command

Roles: coordinator.

Cancel a queued command in this project (coordinator only)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Command run id (uuid). |

### command_output

Roles: coordinator, worker.

Trailing output lines for a command run (own runs for workers; default tail 40, max 400).

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Command run id (uuid). |
| `tail` | integer | no | Trailing lines to return (default 40, max 400). |

### command_status

Roles: coordinator, worker.

Command status, progress, elapsed time and log size for one run id (own runs for workers).

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Command run id (uuid). |

### get_system_load

Roles: coordinator, worker.

Sample RAM/CPU and the heavy-command queue. Check before starting several run_command calls.

No parameters.

### kill_command

Roles: coordinator, worker.

Kill a running command tree (own runs for workers; any run in the project for coordinators).

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Command run id (uuid). |
| `reason` | string | no | Optional reason shown to the owning agent. |

### list_commands

Roles: coordinator, worker.

List active (and optionally finished) command runs. Workers see only their own.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | no | Restrict to one agent (coordinator only; workers always see their own). |
| `finished` | boolean | no | When true, include recently finished runs. |

### move_command_to_front

Roles: coordinator.

Move a queued command to the front of the heavy queue (coordinator only)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Command run id (uuid). |

### read_command_output

Roles: coordinator, worker.

Read a page of numbered lines from a command run log (own runs for workers; max 400).

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `from` | integer | yes | 1-based start line. |
| `id` | string | yes | Command run id (uuid). |
| `lines` | integer | no | How many lines to return (default 100, max 400). |

### run_command

Roles: coordinator, worker.

Run a command through the device queue (argv, description?, cwd?, class?, wait?=notify, env?, secrets?, secret_env?, secret_repo?). Always give description: one plain line (up to 80 characters) saying what the command is for, such as 'Full check of the Providers page change'; the user reads it on the Commands page. Use wait=notify for tests/e2e/builds, then end the turn — the result arrives as a message. Check get_system_load before starting several.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `argv` | array of string | yes | Argument vector including the program. |
| `class` | string | no | Optional class: test, e2e, build, server, other. |
| `cwd` | string | no | Absolute cwd inside the project or agent workspace. |
| `description` | string | no | One plain line (up to 80 characters) on what the command is for, shown to the user on the Commands page. Optional. |
| `env` | array | no | Extra environment bindings. |
| `secret_env` | string | no | Environment label for secret lookup. |
| `secret_repo` | string | no | Repo id used to prefer a repo-scoped secret. |
| `secrets` | array of string | no | Secret names to inject as environment variables. |
| `wait` | string | no | Wait mode: `notify` (default) or `detached`. |

### search_command_output

Roles: coordinator, worker.

Search a command run log (case-insensitive substring; own runs for workers).

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `context` | integer | no | Context lines around each hit (default 1). |
| `id` | string | yes | Command run id (uuid). |
| `max_hits` | integer | no | Max hits to return (default 20). |
| `query` | string | yes | Case-insensitive substring to find. |

### set_command_limits

Roles: coordinator.

Set command admission limits (heavy_cap?, min_ram_available_percent?, max_cpu_percent?, act_ram_percent?, memory_policy warn|ask|auto?; coordinator only)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `act_ram_percent` | integer | no | Used-RAM percent that triggers the act policy. |
| `heavy_cap` | integer | no | Max concurrent heavy commands. |
| `max_cpu_percent` | integer | no | Max CPU percent to start heavy work. |
| `memory_policy` | string | no | Memory act policy: `warn`, `ask`, or `auto`. |
| `min_ram_available_percent` | integer | no | Min available RAM percent to start heavy work. |

## Storage and attachments

Shared files and attachments.

### cleanup_storage

Roles: coordinator, worker.

Remove free or auto storage items. Keep items are never deleted by an agent; they are sent for user approval.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `items` | variant | yes | Item ids, or `"all_free"` / `"all_free_and_auto"`. |

### get_attachment

Roles: coordinator, worker.

Show one attachment in this project (name, mime, size, path)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Attachment id in the caller's project. |
| `repo` | string | no | Repo id when the project has several repos. Used only with `target`. |
| `target` | string | no | Repo-relative folder to copy into. Coordinator only; omitted keeps unpack-only. |

### get_storage

Roles: coordinator, worker.

Show this project's storage totals and the largest items. Keep items are never deleted by an agent.

No parameters.

### list_attachments

Roles: coordinator, worker.

List attachments in this project (default 20, max 100)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `limit` | integer | no | Maximum number of attachments (default 20, max 100). |

### release_workspace

Roles: coordinator, worker.

Give back your worktree without deleting files.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `repo` | string | no | Repository id; omit to act on every checkout. |

### request_workspace

Roles: coordinator, worker.

Create or return your worktree in the project zone. The live session is not restarted.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `branch` | string | no | Branch to check out or create; defaults to today's naming. |
| `repo` | string | no | Repository id; defaults to the agent's primary repo. |

### sync_workspace

Roles: coordinator, worker.

Fast-forward your worktree onto the default branch. History is never rewritten.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `repo` | string | no | Repository id; omit to act on every checkout. |

### unpack_attachment

Roles: coordinator, worker.

Unpack a zip / tar / tar.gz attachment into its own folder (links and device files are skipped). Read the files from the returned folder. With target, proposes copying the unpacked folder into the repo. Keep non-code material out of git: use a path that is in .gitignore or outside the code tree.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Attachment id in the caller's project. |
| `repo` | string | no | Repo id when the project has several repos. Used only with `target`. |
| `target` | string | no | Repo-relative folder to copy into. Coordinator only; omitted keeps unpack-only. |

## Secrets

Named secrets that agents use without seeing the values.

### list_secrets

Roles: coordinator, worker.

List secret names for this project (no values). Optional repo id and env.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `env` | string | no | Optional environment label. |
| `repo` | string | no | Optional repository id. Project-scoped secrets are always included. |

### propose_secret

Roles: coordinator, worker.

Propose a secret for local work, or a new value for an existing one (same name, env and repo). Local/test credentials only, never production keys. The user approves it in Changes; the value is stored hidden and never shown back. Agents cannot delete secrets.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `description` | string | no | What the value is for. |
| `env` | string | no | Environment label; `default` when omitted. |
| `name` | string | yes | Variable name, e.g. `DATABASE_URL`. |
| `reason` | string | no | Why it is proposed, shown to the user. |
| `repo` | string | no | Repository id or name; the whole project when omitted. |
| `value` | string | yes | The value: local or test credentials only, never production keys. |

## Project and settings

Project identity, isolation, settings, autonomy, templates and tooling.

### apply_template

Roles: coordinator.

Apply a template to this project as one changeset; sensitive items wait for the user's approval

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `template` | string | yes | Template id from `list_templates`. |

### attach_skill

Roles: coordinator.

Attach a skill to a task (Safe; applied immediately)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `skill` | string | yes | Skill name. |
| `task` | string | yes | Task id. |

### changeset_status

Roles: coordinator.

Get a changeset reason, author and one line per item

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Changeset uuid. |

### get_autonomy

Roles: coordinator.

Get autonomy mode, state, failure limit and budget use

No parameters.

### get_onboarding_findings

Roles: coordinator.

Get onboarding findings for a changeset id (names and counts only)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Changeset uuid. |

### get_project

Roles: coordinator.

Get this project's name, description, icon, root, repos, isolation and coordinator edit switch

No parameters.

### get_project_settings

Roles: coordinator.

Get project settings (section?: all|roles|autonomy|rules|secrets|repos|changesets)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `section` | string | no | Section: all, roles, autonomy, rules, secrets, repos or changesets. |

### list_mcp_servers

Roles: coordinator.

List MCP servers for this project (names, transport, roles, enabled, source, env/header names, secret names; never values)

No parameters.

### list_skills

Roles: coordinator.

List skills for this project (name, description, roles, enabled, source kind, global or project)

No parameters.

### list_templates

Roles: coordinator.

List project templates: id, name, and what each one carries

No parameters.

### onboard_project

Roles: coordinator.

Onboard this project: scan repos and propose one settings changeset

No parameters.

### preview_template

Roles: coordinator.

Preview applying a template to this project: lines to add (+), keep (~) or skip (=). Writes nothing

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `template` | string | yes | Template id from `list_templates`. |

### propose_settings_change

Roles: coordinator.

Propose settings changes (reason, items[] tagged JSON). Safe items apply now; sensitive items wait for the user. set_repo_access takes access write, read, none or default.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `items` | array | yes | Tagged JSON objects (`{"type":"set_role_model",...}`). |
| `reason` | string | yes | Why the batch is proposed. |

### request_mcp_server

Roles: coordinator.

Request one MCP server (catalog or json, optional name, roles, reason, secrets mapping of env/header to existing secret names). Waits for the user's approval.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `catalog` | string | no | Catalog entry id. |
| `json` | string | no | Pasted MCP JSON for one server. |
| `name` | string | no | Optional rename. |
| `reason` | string | yes | Why the server is requested. |
| `roles` | array of string | no | Role names. Empty means every role. |
| `secrets` | object | no | Env or header name → existing project secret name. |

### rescan_project

Roles: coordinator.

Rescan this project's folder and return a short summary

No parameters.

### set_project_isolation

Roles: coordinator.

Set project isolation mode (in_place or worktrees)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `mode` | string | yes | Isolation mode: `in_place` or `worktrees`. |

### undo_change

Roles: coordinator.

Undo applied items of a changeset (id, index?)

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | yes | Changeset uuid. |
| `index` | integer | no | Item index; omit to undo every applied item. |

### undo_project_identity

Roles: coordinator.

Undo the last identity change (name, description or icon)

No parameters.

### update_project

Roles: coordinator.

Update this project's name, description or emoji icon. The user can undo the change.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `description` | string | no | New description; empty string clears it (max 140 characters). |
| `icon_color` | string | no | Palette colour for an emoji icon (requires `icon_emoji`). |
| `icon_emoji` | string | no | Emoji grapheme for an emoji icon (requires `icon_color`). |
| `name` | string | no | New display name. |

## Feed, usage and statistics

Activity feed, account usage and project statistics.

### get_model_stats

Roles: coordinator.

Get this project's model stats and token-per-task hints

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `role` | string | no | Restrict rows and hints to one role. |
| `window` | string | no | Window: `last7_days`, `last30_days`, `all`. Default `last30_days`. |

### get_usage

Roles: coordinator.

Get this project's token usage summary and budget statuses

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `group` | string | no | Group: `project`, `role`, `agent`, `task`, `model`. Default `role`. |
| `window` | string | no | Window: `today`, `last_7_days`, `this_week`, `this_month`, `all`. Default `today`. |

### post_status

Roles: coordinator.

Post a short status line to the project feed

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `text` | string | yes | Status line for the project feed. |

## Preview

Preview running work.

### capture_preview_screenshot

Roles: coordinator.

Take a PNG screenshot of a web server an agent started (port from list_preview_servers, optional path such as /settings). Returns the attachment id, which send_message can forward

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |
| `path` | string | no | Page path starting with `/`; `/` when omitted. |
| `port` | integer | yes | Port of one of the agent's detected servers. |

### list_preview_servers

Roles: coordinator.

List the TCP servers an agent's processes are listening on (port, label, state), running ones first. Test runs are left out, and only the last few stopped servers stay listed for ten minutes

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `agent` | string | yes | Agent id (uuid). |
