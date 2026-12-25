import { signal } from "nsh";
import type { ChangesetDto, Command, Message, RuleView } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";

export const MA_PROJECT = SAMPLE_WORKSPACE_PROJECT.id;
export const MA_ONE = "aaaaaaaa-aaaa-4aaa-8aaa-0000000000c1";
export const MA_TWO = "aaaaaaaa-aaaa-4aaa-8aaa-0000000000c2";
export const MA_RULE = "aaaaaaaa-aaaa-4aaa-8aaa-0000000000a1";
const REPO = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
const COORD = SAMPLE_AGENTS.find((agent) => agent.kind === "coordinator")!;
const WORKER = SAMPLE_AGENTS.find((agent) => agent.kind === "worker")!;

function sheet(id: string, pending: number): ChangesetDto {
  return {
    id,
    project: MA_PROJECT,
    author: { type: "agent", agent: COORD.id },
    reason: "setup",
    created_at: 1_700_000_000_000,
    items: Array.from({ length: pending }, (_, index) => ({
      index,
      kind: {
        type: "import_secrets",
        repo: REPO,
        relative: `.env.${index}`,
        env: "default",
        items: [{ name: "API_TOKEN", description: "" }],
        delete_source: false,
      },
      status: "pending",
      error: null,
      has_undo: false,
    })),
  };
}

function rule(id: string, title: string): RuleView {
  return {
    record_id: id,
    title,
    body: title,
    scope: { type: "project" },
    tags: [],
    status: "proposed",
    source: { type: "agent" },
    proposed_by: { type: "agent", id: COORD.id },
    created_at: 1_700_000_000_000,
    checks: [],
  } as unknown as RuleView;
}

function message(n: number, subject: string, target?: Message["target"], body?: string): Message {
  return {
    id: `22222222-2222-4222-8222-0000000000${String(n).padStart(2, "0")}`,
    project_id: MA_PROJECT,
    from: { type: "agent", id: COORD.id },
    to: { type: "agent", id: WORKER.id },
    kind: "note",
    subject,
    body: body ?? `${subject} body`,
    created_at: 1_700_000_000_000 + n,
    ...(target != null ? { target } : {}),
  };
}

export const MA_MESSAGES: Message[] = [
  message(1, "Approve the env import", { type: "changeset", id: MA_ONE }),
  message(2, "Review the setup", { type: "changeset", id: MA_TWO }),
  message(
    3,
    "Rule proposal",
    { type: "rule", id: MA_RULE },
    "Approve or reject the proposed rule: Run tests before commit",
  ),
  message(
    4,
    "Rule proposals",
    { type: "rule_proposals" },
    "3 imported rule proposals wait for review. Approve or reject them in Rules → Proposed, or ask the coordinator to decide.",
  ),
  message(5, "Secrets need a look", { type: "page", page: "secrets" }),
  message(6, "Plain note"),
];

/** In-memory state behind the message-actions harness. */
export function createMessageActionsState() {
  const sheets = new Map<string, ChangesetDto>([
    [MA_ONE, sheet(MA_ONE, 1)],
    [MA_TWO, sheet(MA_TWO, 2)],
  ]);
  const proposed = signal<RuleView[]>([
    rule(MA_RULE, "Run tests before commit"),
    rule("aaaaaaaa-aaaa-4aaa-8aaa-0000000000a2", "Keep files small"),
    rule("aaaaaaaa-aaaa-4aaa-8aaa-0000000000a3", "No unwrap"),
  ]);
  const log = signal("");

  /** Output for the commands this harness knows, else null. */
  function answer(command: Command): object | null {
    log.set(`${log()} ${command.type}`);
    switch (command.type) {
      case "list_messages":
        return { type: "messages", messages: MA_MESSAGES };
      case "list_rules":
        return { type: "rules", rules: command.statuses.includes("proposed") ? proposed() : [] };
      case "get_changeset":
        return { type: "changeset", changeset: sheets.get(command.id) };
      case "approve_change":
      case "reject_change": {
        const current = sheets.get(command.id)!;
        const status = command.type === "approve_change" ? "applied" : "rejected";
        const next = {
          ...current,
          items: current.items.map((item) =>
            item.index === command.index ? { ...item, status } : item,
          ),
        } as ChangesetDto;
        sheets.set(command.id, next);
        return { type: "changeset", changeset: next };
      }
      case "get_rule": {
        const found = proposed().find((item) => item.record_id === command.rule_id);
        const view = found ?? { ...rule(command.rule_id, "Run tests before commit"), status: "active" };
        return { type: "rule", rule: view, history: [] };
      }
      case "approve_rule":
        proposed.set(proposed().filter((item) => item.record_id !== command.rule_id));
        return { type: "rule", rule: { ...rule(command.rule_id, "x"), status: "active" }, history: [] };
      default:
        return null;
    }
  }

  return { answer, log, proposed };
}
