import { View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../../../api";
import { PROTOCOL_VERSION } from "../../../api/constants";
import { FakeWebSocket } from "../../../api/fake-socket";
import type {
  AutonomyState, ClientMessage, CommandOutput, Event, FeedEntryDto,
  QuestionDto, ReportDto, RequestId, ServerMessage,
} from "../../../generated";
import { THREE_SERVERS, THREE_SHOTS } from "../../preview/fixtures";
import { MOCK_PAGE_PNG } from "../../preview/shot-images";
import { SAMPLE_AGENTS } from "../sample-agents";
import { FeedHarnessTools } from "./feed-harness-tools";
import { FeedScreen } from "./feed-screen";
import {
  FEED_CHAT, FEED_COORD, FEED_ENTRIES, FEED_POLICY, FEED_PROJECT,
  FEED_RUNNING, FEED_STOPPED, FEED_TASKS, OTHER_PROJECT,
  REPORT_BLOCKED_DTO, REPORT_DONE_DTO, olderFeedPage,
} from "./feed-fixtures";
import { ANSWERED_QUESTION, ESCALATED_QUESTION, FEED_QUESTION_ENTRY } from "./feed-question-fixtures";
import { questionChangedEvent, replyQuestionCommand } from "./feed-harness-questions-cmd";

export type FeedHarnessOptions = {
  readonly failLoads?: boolean;
  readonly empty?: boolean;
  readonly stopped?: boolean;
  readonly tools?: boolean;
  readonly questions?: boolean;
  /** The coordinator has servers up and screenshots. */
  readonly preview?: boolean;
};

/**
 * Feed screen harness with a fake daemon for reports, feed and autonomy.
 */
export function mountFeedHarness(options: FeedHarnessOptions = {}): void {
  const showTools = options.tools !== false && options.empty !== true;
  function Harness() {
    const socket = new FakeWebSocket({ autoOpen: true });
    const ready = signal(false);
    const mounted = signal(true);
    const empty = signal(options.empty === true);
    const older = signal(false);
    const failLoads = signal(options.failLoads === true);
    const autonomy = signal<AutonomyState>(
      options.stopped === true ? FEED_STOPPED : FEED_RUNNING,
    );
    const liveReports = signal<ReportDto[]>(
      options.empty === true ? [] : [REPORT_DONE_DTO, REPORT_BLOCKED_DTO],
    );
    const liveFeed = signal<FeedEntryDto[]>(
      options.empty === true
        ? []
        : options.questions === true
          ? [...FEED_ENTRIES, FEED_QUESTION_ENTRY]
          : [...FEED_ENTRIES],
    );
    const liveQuestions = signal<QuestionDto[]>(
      options.questions === true ? [ESCALATED_QUESTION] : [],
    );

    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });

    const originalSend = socket.send.bind(socket);
    socket.send = (data: string) => {
      originalSend(data);
      void handleClientMessage(data);
    };

    async function handleClientMessage(raw: string): Promise<void> {
      let message: ClientMessage;
      try {
        message = JSON.parse(raw) as ClientMessage;
      } catch {
        return;
      }
      if (message.type === "hello") {
        reply({
          type: "welcome",
          protocol_version: PROTOCOL_VERSION,
          daemon_version: "0.0.0-test",
        });
        queueMicrotask(() => ready.set(true));
        return;
      }
      if (message.type !== "request") {
        return;
      }
      const { id, command } = message;
      if (untracked(() => failLoads())) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "internal", message: "feed unavailable" },
          },
        });
        return;
      }
      if (command.type === "list_feed") {
        replyOk(id, { type: "feed", entries: pageFeed(command.before, command.limit) });
        return;
      }
      if (command.type === "list_reports") {
        replyOk(id, {
          type: "reports",
          reports: untracked(() => (empty() ? [] : liveReports())),
        });
        return;
      }
      if (command.type === "get_autonomy") {
        replyOk(id, {
          type: "autonomy",
          policy: FEED_POLICY,
          state: untracked(() => autonomy()),
          tokens_used: 0,
          minutes_used: 0,
        });
        return;
      }
      if (command.type === "pause_autonomy" || command.type === "resume_autonomy") {
        autonomy.set(
          command.type === "pause_autonomy" ? FEED_STOPPED : FEED_RUNNING,
        );
        replyOk(id, { type: "done" });
        pushEvent({ type: "autonomy_changed", project: FEED_PROJECT.id });
        return;
      }
      if (
        replyQuestionCommand(
          command,
          id,
          liveQuestions,
          replyOk,
          (failId, message) =>
            reply({
              type: "response",
              id: failId,
              outcome: {
                status: "failure",
                error: { code: "not_found", message },
              },
            }),
          (answered) => pushEvent(questionChangedEvent(answered)),
        )
      ) {
        return;
      }
      if (options.preview === true) {
        if (command.type === "list_preview_servers") {
          replyOk(id, { type: "preview_servers", servers: THREE_SERVERS.map((s) => ({ ...s })) });
          return;
        }
        if (command.type === "list_preview_screenshots") {
          replyOk(id, { type: "attachments", attachments: THREE_SHOTS.map((s) => ({ ...s })) });
          return;
        }
        if (command.type === "get_attachment_content") {
          replyOk(id, { type: "attachment_content", mime: "image/png", data_base64: MOCK_PAGE_PNG });
          return;
        }
      }
      if (command.type === "tail_events") {
        const chat = untracked(() => empty()) ? [] : FEED_CHAT;
        const events = chat
          .filter(
            (event) =>
              event.agent_id === command.agent && event.seq > command.after_seq,
          )
          .slice(0, command.limit);
        replyOk(id, { type: "agent_events", events });
        return;
      }
      replyOk(id, { type: "done" });
    }

    function pageFeed(
      before: string | undefined,
      limit: number | undefined,
    ): FeedEntryDto[] {
      const newestFirst = [...allFeed()].sort(
        (a, b) => b.at - a.at || b.id.localeCompare(a.id),
      );
      const start =
        before == null
          ? 0
          : newestFirst.findIndex((entry) => entry.id === before) + 1;
      const size = limit ?? 50;
      return newestFirst.slice(Math.max(0, start), Math.max(0, start) + size);
    }

    function allFeed(): FeedEntryDto[] {
      return untracked(() => {
        if (empty()) {
          return [];
        }
        if (older()) {
          return [...olderFeedPage(), ...liveFeed()];
        }
        return liveFeed();
      });
    }

    function replyOk(id: RequestId, output: CommandOutput): void {
      reply({
        type: "response",
        id,
        outcome: { status: "success", output },
      });
    }

    function reply(message: ServerMessage): void {
      queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
    }

    function pushEvent(event: Event): void {
      reply({ type: "event", event });
    }

    function remount(): void {
      mounted.set(false);
      queueMicrotask(() => mounted.set(true));
    }

    function pushLive(): void {
      const report: ReportDto = {
        ...REPORT_DONE_DTO,
        id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb3",
        summary: "Live report landed once.",
        created_at: REPORT_BLOCKED_DTO.created_at + 10_000,
      };
      const entry: FeedEntryDto = {
        id: "cccccccc-cccc-4ccc-8ccc-ccccccccccc4",
        project: FEED_PROJECT.id,
        at: report.created_at,
        kind: { kind: "report", report: report.id },
        text: "Live report landed once.",
      };
      liveReports.set([...liveReports(), report]);
      liveFeed.set([...liveFeed(), entry]);
      pushEvent({ type: "report_created", report });
      pushEvent({ type: "feed_appended", entry });
      pushEvent({ type: "report_created", report });
      pushEvent({ type: "feed_appended", entry });
    }

    function pushOther(): void {
      pushEvent({
        type: "feed_appended",
        entry: {
          id: "cccccccc-cccc-4ccc-8ccc-ccccccccccc9",
          project: OTHER_PROJECT,
          at: REPORT_BLOCKED_DTO.created_at + 20_000,
          kind: { kind: "status" },
          text: "other-project-status",
        },
      });
    }

    client.start();
    return (
      <View class="flex-1">
        <If when={showTools}>
          <FeedHarnessTools
            onAllow={() => failLoads.set(false)}
            onReloadFail={() => {
              failLoads.set(true);
              remount();
            }}
            onOlder={() => {
              older.set(true);
              remount();
            }}
            onStop={() => {
              autonomy.set(FEED_STOPPED);
              pushEvent({ type: "autonomy_changed", project: FEED_PROJECT.id });
            }}
            onLive={() => pushLive()}
            onOther={() => pushOther()}
            onResolveQuestion={() => {
              liveQuestions.set([ANSWERED_QUESTION]);
              pushEvent(questionChangedEvent(ANSWERED_QUESTION));
            }}
          />
        </If>
        <If when={ready() && mounted()}>
          <View class="flex-1 min-h-0">
            <FeedScreen
              project={FEED_PROJECT}
              client={client}
              coordinator={empty() ? null : FEED_COORD}
              agents={SAMPLE_AGENTS}
              tasks={FEED_TASKS}
              pending={[]}
              onSend={() => undefined}
              onOpenTask={() => undefined}
            />
          </View>
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
