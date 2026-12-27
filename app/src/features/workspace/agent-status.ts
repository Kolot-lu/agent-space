import type {
  AgentId,
  AgentStatus,
  CommandRun,
  PermissionRequest,
  QuestionDto,
} from "../../generated";
import { statusToken, type StatusKind } from "../../ui";
import { selectAgentActiveRun } from "../commands";
import { formatLimitClock, limitSidebarHint } from "./limit-copy";

/** Presentation of one agent state: the same icon and words in every view. */
export type AgentStatusView = {
  readonly kind: StatusKind;
  /** Short status word for badges and accessibility. */
  readonly label: string;
  /** Sidebar hint (status word or short detail). */
  readonly hint: string;
  /** One plain sentence for the hover hint. */
  readonly tooltip: string;
};

/** What an agent's own status does not say. */
export type AgentFacts = {
  /** A permission request of this agent waits for the user. */
  readonly permission?: boolean;
  /** A question this agent waits on is with the user. */
  readonly question?: boolean;
  /** Its running or queued command; `position` is the place in the queue. */
  readonly command?: { readonly position: number | null } | null;
};

/** The facts about one agent out of the project's lists. */
export function agentFacts(
  agent: AgentId,
  pending: readonly PermissionRequest[],
  questions: readonly QuestionDto[],
  runs: readonly CommandRun[],
): AgentFacts {
  const run = selectAgentActiveRun(runs, agent);
  return {
    permission: pending.some((request) => request.agent_id === agent),
    question: questions.some(
      (question) =>
        question.status === "escalated" &&
        (question.asker === agent || question.waiting?.includes(agent) === true),
    ),
    command:
      run == null
        ? null
        : { position: run.status.type === "queued" ? run.status.position : null },
  };
}

/**
 * Maps every {@link AgentStatus} variant to design kinds and words.
 * Keep all status presentation here — do not scatter string switches in UI.
 * `queuePosition` (1-based) marks an agent waiting for a session slot.
 * When several states apply: failed, needs you, working, waiting for a command,
 * provider limit, then the rest.
 */
export function mapAgentStatus(
  status: AgentStatus,
  queuePosition: number | null = null,
  facts: AgentFacts = {},
): AgentStatusView {
  if (status.type === "failed") {
    return view("failed", "failed", `Failed: ${status.reason}`);
  }
  if (status.type === "waiting_permission" || facts.permission === true) {
    return view("permission", "permission", "Needs you: a permission request is waiting", "Needs you");
  }
  if (facts.question === true) {
    return view("question", "question", "Needs you: a question is waiting for your answer");
  }
  if (status.type === "running") {
    return view("running", "running", "Running: working on a turn");
  }
  if (facts.command != null && (status.type === "idle" || status.type === "asleep")) {
    const position = facts.command.position;
    const where = position == null ? "it is running" : `number ${position} in the queue`;
    return view("command", "waiting for a command", `Waiting for its command, ${where}`);
  }
  if (queuePosition != null && (status.type === "created" || status.type === "asleep")) {
    return view(
      "queued",
      `waiting for a slot (#${queuePosition})`,
      `Queued for a session slot (#${queuePosition})`,
    );
  }
  switch (status.type) {
    case "created":
      return view("queued", "created", "Created: not started yet", "Created");
    case "starting":
      return view("starting", "starting", "Starting up");
    case "idle":
      return view("ready", "idle", "Idle: ready for a message");
    case "waiting_limit":
      return view(
        "limit",
        limitSidebarHint(status),
        status.resets_at == null
          ? "Waiting for the provider limit to reset"
          : `Waiting for the provider limit until ${formatLimitClock(status.resets_at)}`,
      );
    case "pausing":
      return view("paused", "pausing", "Pausing after the current step", "Pausing");
    case "paused":
      return view("paused", "paused", "Paused: resume it to continue");
    case "asleep":
      return view("asleep", "asleep", "Asleep: wakes on your next message");
    case "stopped":
      return view("stopped", "stopped", "Stopped: start it again from its window");
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

function view(
  kind: StatusKind,
  hint: string,
  tooltip: string,
  label: string = statusToken(kind).label,
): AgentStatusView {
  return { kind, label, hint, tooltip };
}

/**
 * Status pill text in the agent detail header: asleep and queued agents say what
 * happens next.
 */
export function agentStatusPillLabel(view: AgentStatusView): string {
  if (view.kind === "queued" && view.label !== "Created") {
    return view.tooltip;
  }
  if (view.kind === "asleep") {
    return "Asleep · wakes on your next message";
  }
  return view.label;
}

/**
 * Right-side sidebar slot while waiting on a provider limit.
 * Clock only when `resets_at` is known (design); full phrase lives in
 * {@link mapAgentStatus}'s `hint`.
 */
export function limitResumeHint(status: AgentStatus): string | null {
  if (status.type !== "waiting_limit" || status.resets_at == null) {
    return null;
  }
  return formatLimitClock(status.resets_at);
}

/** Badge className for the mapped status kind. */
export function agentStatusBadgeClass(kind: StatusKind): string {
  return statusToken(kind).className;
}
