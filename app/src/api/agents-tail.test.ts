import { expect, test } from "nsh/test";
import type { AgentEvent, ClientMessage } from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import {
  DEFAULT_TAIL_EVENTS_LIMIT,
  tailAllEvents,
  tailEvents,
} from "./agents";
import { openedClient } from "./fake-client";
import type { FakeWebSocket } from "./fake-socket";

const AGENT = SAMPLE_AGENTS[1]!.id;

function buildTimeline(total: number): AgentEvent[] {
  return Array.from({ length: total }, (_, index) => {
    const seq = index + 1;
    const isLast = index === total - 1;
    return {
      agent_id: AGENT,
      seq,
      at: seq,
      kind: isLast
        ? { type: "user_message" as const, text: "second-user-turn" }
        : { type: "assistant_text" as const, text: `chunk-${seq}` },
    };
  });
}

function installTailResponder(
  socket: FakeWebSocket,
  timeline: readonly AgentEvent[],
  maxPage: number = Number.MAX_SAFE_INTEGER,
): void {
  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    let message: ClientMessage;
    try {
      message = JSON.parse(data) as ClientMessage;
    } catch {
      return;
    }
    if (message.type !== "request" || message.command.type !== "tail_events") {
      return;
    }
    const { id, command } = message;
    const events = timeline
      .filter((event) => event.seq > command.after_seq)
      .slice(0, Math.min(command.limit, maxPage));
    queueMicrotask(() => {
      socket.simulateMessage(
        JSON.stringify({
          type: "response",
          id,
          outcome: {
            status: "success",
            output: { type: "agent_events", events },
          },
        }),
      );
    });
  };
}

test("a single first page drops events past the default limit", async () => {
  const timeline = buildTimeline(DEFAULT_TAIL_EVENTS_LIMIT + 25);
  const { client, socket } = await openedClient();
  installTailResponder(socket, timeline);
  const page = await tailEvents(client, AGENT, 0);
  expect(page).toHaveLength(DEFAULT_TAIL_EVENTS_LIMIT);
  expect(
    page.some(
      (event) =>
        event.kind.type === "user_message" &&
        event.kind.text === "second-user-turn",
    ),
  ).toBe(false);
  client.dispose();
});

test("tailAllEvents pages to the end and keeps the newest", async () => {
  const total = DEFAULT_TAIL_EVENTS_LIMIT + 25;
  const timeline = buildTimeline(total);
  const { client, socket } = await openedClient();
  installTailResponder(socket, timeline);
  const loaded = await tailAllEvents(client, AGENT);
  expect(loaded).toHaveLength(total);
  const last = loaded[loaded.length - 1];
  expect(last?.kind).toEqual({ type: "user_message", text: "second-user-turn" });
  client.dispose();
});

test("tailAllEvents stops on an empty first page", async () => {
  const { client, socket } = await openedClient();
  installTailResponder(socket, []);
  const loaded = await tailAllEvents(client, AGENT);
  expect(loaded).toEqual([]);
  client.dispose();
});

test("tailAllEvents reads on after a page the daemon cut short", async () => {
  const timeline = buildTimeline(25);
  const { client, socket } = await openedClient();
  installTailResponder(socket, timeline, 10);
  const loaded = await tailAllEvents(client, AGENT);
  expect(loaded.map((event) => event.seq)).toEqual(timeline.map((event) => event.seq));
  client.dispose();
});
