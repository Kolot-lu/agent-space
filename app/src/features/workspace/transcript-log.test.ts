import { expect, test } from "nsh/test";
import type { AgentEvent, AgentEventKind } from "../../generated";
import { mergeAgentEvents } from "./merge-events";
import { buildTranscriptItems } from "./transcript";
import { createTranscriptLog } from "./transcript/log";
import { createPacer } from "./transcript/pace";

const AGENT = "11111111-1111-4111-8111-111111111111";

function ev(seq: number, kind: AgentEventKind): AgentEvent {
  return { agent_id: AGENT, seq, at: seq * 10, kind };
}

const text = (value: string): AgentEventKind => ({ type: "assistant_text", text: value });

let state = 7;
function random(below: number): number {
  state = (state * 48_271) % 2_147_483_647;
  return state % below;
}

const callId = () => `c${random(4)}`;
const KINDS: readonly (() => AgentEventKind)[] = [
  () => ({ type: "user_message", text: "u" }),
  () => text(`a${random(9)} `),
  () => text(`b${random(9)} `),
  () => text(`c${random(9)} `),
  () => ({ type: "thought", text: "t" }),
  () => ({ type: "tool_call", call_id: callId(), title: `T${random(9)}`, tool_kind: "read" }),
  () => ({ type: "tool_result", call_id: callId(), status: "completed", output: "o" }),
  () => ({ type: "usage", usage: { input: 1, output: 1, cache_read: 0, cache_write: 0 } }),
  () => ({ type: "turn_finished", stop_reason: "end_turn" }),
  () => ({ type: "error", message: "e" }),
  () => ({ type: "exited", exit_code: 1 }),
  () => ({ type: "permission_requested", request_id: `p${random(3)}` }),
];

/** Events in an order where some arrive late. */
function lateOrder(events: readonly AgentEvent[]): AgentEvent[] {
  const order = [...events];
  for (let i = 0; i < order.length - 1; i += 1) {
    if (random(4) === 0) {
      const j = i + random(order.length - i);
      [order[i], order[j]] = [order[j]!, order[i]!];
    }
  }
  return order;
}

test("late and repeated events give the rows of a full build", async () => {
  for (let round = 0; round < 100; round += 1) {
    // A test's synchronous stretch has a budget.
    await new Promise((resolve) => setTimeout(resolve, 0));
    const events = Array.from({ length: 1 + random(30) }, (_, index) =>
      ev(index + 1, KINDS[random(KINDS.length)]!()),
    );
    const log = createTranscriptLog();
    const seen: AgentEvent[] = [];
    for (const event of lateOrder(events)) {
      log.add(event);
      seen.push(event);
      if (random(6) === 0) {
        expect(log.add(seen[random(seen.length)]!)).toBe(false);
      }
      expect(log.snapshot().items).toEqual(buildTranscriptItems(mergeAgentEvents([], seen)));
    }
  }
});

test("finished rows stay the same objects while text is appended", () => {
  const log = createTranscriptLog();
  log.reset([
    ev(1, { type: "user_message", text: "go" }),
    ev(2, { type: "tool_call", call_id: "c", title: "Read", tool_kind: "read" }),
    ev(3, { type: "tool_result", call_id: "c", status: "completed" }),
    ev(4, text("Hello")),
  ]);
  const before = log.snapshot().items;
  log.add(ev(5, text(" world")));
  const after = log.snapshot().items;
  expect(after.length).toBe(3);
  expect(after[0]).toBe(before[0]);
  expect(after[1]).toBe(before[1]);
  expect(after[2]).not.toBe(before[2]);
  expect(after[2]).toEqual({ type: "message", id: "4", text: "Hello world", streaming: true });
});

/** A long history that counts how often its events are read. */
function countedHistory(turns: number): { events: AgentEvent[]; reads: () => number } {
  let reads = 0;
  const events: AgentEvent[] = [];
  for (let turn = 0; turn < turns; turn += 1) {
    for (const kind of [{ type: "user_message", text: "q" } as const, text("a"), text("b")]) {
      events.push({
        agent_id: AGENT,
        seq: events.length + 1,
        at: events.length,
        get kind(): AgentEventKind {
          reads += 1;
          return kind;
        },
      });
    }
  }
  return { events, reads: () => reads };
}

test("a new event reads no earlier one, after a short history as after a long one", () => {
  for (const turns of [2, 2_000]) {
    const history = countedHistory(turns);
    const log = createTranscriptLog();
    log.reset(history.events);
    const loaded = history.reads();
    const rows = log.snapshot().items.length;
    for (let i = 1; i <= 50; i += 1) {
      log.add(ev(history.events.length + i, text("more ")));
    }
    expect(history.reads()).toBe(loaded);
    expect(log.snapshot().items.length).toBe(rows);
  }
});

test("requests that come together run once, and the last one is served", async () => {
  let wanted = 0;
  const served: number[] = [];
  const pacer = createPacer(() => served.push(wanted), 40);
  for (let i = 0; i < 20; i += 1) {
    wanted += 1;
    pacer.request();
  }
  await new Promise((resolve) => setTimeout(resolve, 10));
  expect(served).toEqual([20]);
  wanted = 21;
  pacer.request();
  wanted = 22;
  pacer.request();
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(served).toEqual([20, 22]);
  pacer.request();
  pacer.cancel();
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(served).toEqual([20, 22]);
});
