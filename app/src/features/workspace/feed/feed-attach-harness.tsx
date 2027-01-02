import { Text, View, signal } from "nsh";
import type { AgentEvent, AttachmentDto, AttachmentId } from "../../../generated";
import { createFeedFakeDaemon } from "./feed-fake";
import {
  HarnessFeed,
  mountInMainWindow,
  replyFeedBasics,
} from "./feed-harness-parts";
import {
  FEED_CHAT,
  FEED_COORD,
  FEED_ENTRIES,
  REPORT_BLOCKED_DTO,
  REPORT_DONE_DTO,
} from "./feed-fixtures";

const T0 = 1_700_000_100_000;

const STREAM_CHAT: AgentEvent[] = [
  {
    agent_id: FEED_COORD.id,
    seq: 1,
    at: T0 + 10_000,
    kind: { type: "user_message", text: "Please add catalog search." },
  },
  {
    agent_id: FEED_COORD.id,
    seq: 2,
    at: T0 + 15_000,
    kind: {
      type: "assistant_text",
      text: "backend will add catalog search, then frontend takes the cart.",
    },
  },
  {
    agent_id: FEED_COORD.id,
    seq: 3,
    at: T0 + 16_000,
    kind: { type: "turn_finished", stop_reason: "end_turn" },
  },
  {
    agent_id: FEED_COORD.id,
    seq: 4,
    at: T0 + 40_000,
    kind: {
      type: "user_message",
      text: "Show VAT separately on the checkout total.",
    },
  },
  {
    agent_id: FEED_COORD.id,
    seq: 5,
    at: T0 + 41_000,
    kind: {
      type: "assistant_text",
      text: "I'll inspect the checkout module and add a VAT line",
    },
  },
  {
    agent_id: FEED_COORD.id,
    seq: 6,
    at: T0 + 41_100,
    kind: { type: "assistant_text", text: " under the total." },
  },
];

const FILE_ATT: AttachmentDto = {
  id: "11111111-aaaa-4111-8111-aaaaaaaaaaa2",
  name: "checkout-notes.txt",
  mime: "text/plain",
  kind: "text",
  size: 14_336,
  created_at: 1_700_000_100_000,
};

/**
 * Feed harness with a fake attachment upload and a visible last-send line.
 */
export function mountFeedAttachHarness(options?: {
  readonly debug?: boolean;
  readonly working?: boolean;
}): void {
  function Harness() {
    const ready = signal(false);
    const lastSend = signal("");
    const daemon = createFeedFakeDaemon((command, id, replyOk) => {
      const answers = {
        entries: FEED_ENTRIES,
        reports: [REPORT_DONE_DTO, REPORT_BLOCKED_DTO],
        events: options?.working === true ? STREAM_CHAT : FEED_CHAT,
      };
      if (replyFeedBasics(command, id, replyOk, answers)) {
        return true;
      }
      if (command.type === "add_attachment_from_path") {
        replyOk(id, { type: "attachment", attachment: FILE_ATT });
        return true;
      }
      if (command.type === "get_attachments") {
        replyOk(id, { type: "attachments", attachments: [FILE_ATT] });
        return true;
      }
      return false;
    });

    daemon.start(() => ready.set(true));
    return (
      <View class="flex-1">
        <If when={options?.debug === true}>
          <Text testID="feed-attach-last-send">{lastSend()}</Text>
        </If>
        <If when={ready()}>
          <View class="flex-1 min-h-0">
            <HarnessFeed
              client={daemon.client}
              coordinator={
                options?.working === true
                  ? FEED_COORD
                  : { ...FEED_COORD, status: { type: "idle" } }
              }
              pickFiles={async () => ["/tmp/shots/checkout-notes.txt"]}
              onSend={(
                text: string,
                _mode,
                attachments?: readonly AttachmentId[],
              ) => {
                lastSend.set(`${text}|${(attachments ?? []).join(",")}`);
              }}
            />
          </View>
        </If>
      </View>
    );
  }

  mountInMainWindow(Harness);
}
