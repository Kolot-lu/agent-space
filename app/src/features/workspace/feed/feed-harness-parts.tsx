import type { AgentEvent, Command, CommandOutput, RequestId } from "../../../generated";
import { mountInMainWindow } from "../../../shell/mount-harness";
import { SAMPLE_AGENTS } from "../sample-agents";
import { FeedScreen, type FeedScreenProps } from "./feed-screen";
import { FEED_POLICY, FEED_PROJECT, FEED_RUNNING, FEED_TASKS } from "./feed-fixtures";

type ReplyOk = (id: RequestId, output: CommandOutput) => void;

/** `get_autonomy` of a running project: the only autonomy answer the Feed harnesses need. */
export function replyRunningAutonomy(replyOk: ReplyOk, id: RequestId): void {
  replyOk(id, {
    type: "autonomy",
    policy: FEED_POLICY,
    state: FEED_RUNNING,
    tokens_used: 0,
    minutes_used: 0,
  });
}

/** `tail_events` answer: the events of the asked agent after the asked sequence number. */
export function replyTailEvents(
  replyOk: ReplyOk,
  id: RequestId,
  command: Extract<Command, { type: "tail_events" }>,
  source: readonly AgentEvent[],
): void {
  const events = source
    .filter((event) => event.agent_id === command.agent && event.seq > command.after_seq)
    .slice(0, command.limit);
  replyOk(id, { type: "agent_events", events });
}

type FeedAnswers = {
  readonly entries: Extract<CommandOutput, { type: "feed" }>["entries"];
  readonly reports: Extract<CommandOutput, { type: "reports" }>["reports"];
  readonly events: readonly AgentEvent[];
};

/**
 * The answers every Feed harness shares: the feed, the reports, no open questions, a running
 * project and the tail of the events. Returns false for any other command.
 */
export function replyFeedBasics(
  command: Command,
  id: RequestId,
  replyOk: ReplyOk,
  answers: FeedAnswers,
): boolean {
  switch (command.type) {
    case "list_feed":
      replyOk(id, { type: "feed", entries: answers.entries });
      return true;
    case "list_reports":
      replyOk(id, { type: "reports", reports: answers.reports });
      return true;
    case "list_questions":
      replyOk(id, { type: "questions", questions: [] });
      return true;
    case "get_autonomy":
      replyRunningAutonomy(replyOk, id);
      return true;
    case "tail_events":
      replyTailEvents(replyOk, id, command, answers.events);
      return true;
    default:
      return false;
  }
}

/** The Feed of the sample project; a harness sets what differs (client, coordinator, send). */
export function HarnessFeed(
  props: Pick<FeedScreenProps, "client" | "coordinator" | "pickFiles"> & {
    readonly onSend?: FeedScreenProps["onSend"];
  },
) {
  return (
    <FeedScreen
      project={FEED_PROJECT}
      client={props.client}
      coordinator={props.coordinator}
      agents={SAMPLE_AGENTS}
      tasks={FEED_TASKS}
      pending={[]}
      pickFiles={props.pickFiles}
      onSend={props.onSend ?? (() => undefined)}
      onOpenTask={() => undefined}
    />
  );
}

export { mountInMainWindow };
