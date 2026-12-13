import { expect, test } from "nsh/test";
import type { AgentEvent } from "../../generated";
import { appendLiveEvent, mergeAgentEvents } from "./merge-events";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

function ev(seq: number, text: string): AgentEvent {
  return {
    agent_id: AGENT,
    seq,
    at: 1_700_000_000_000 + seq,
    kind: { type: "assistant_text", text },
  };
}

test("merge dedupes by seq and keeps ascending order", () => {
  const history = [ev(1, "a"), ev(2, "b"), ev(4, "d")];
  const live = [ev(2, "b-live"), ev(3, "c")];
  const merged = mergeAgentEvents(history, live);
  expect(merged.map((e) => e.seq)).toEqual([1, 2, 3, 4]);
  expect(merged[1]?.kind.type).toBe("assistant_text");
  if (merged[1]?.kind.type === "assistant_text") {
    expect(merged[1].kind.text).toBe("b-live");
  }
});

test("live events before history finishes are kept", () => {
  const earlyLive = [ev(5, "live-first"), ev(6, "live-second")];
  const history = [ev(1, "h1"), ev(2, "h2")];
  const merged = mergeAgentEvents(history, earlyLive);
  expect(merged.map((e) => e.seq)).toEqual([1, 2, 5, 6]);
  expect(merged.map((e) => (e.kind.type === "assistant_text" ? e.kind.text : ""))).toEqual([
    "h1",
    "h2",
    "live-first",
    "live-second",
  ]);
});

test("appendLiveEvent does not drop or duplicate", () => {
  const base = [ev(1, "a"), ev(2, "b")];
  const withDup = appendLiveEvent(base, ev(2, "b"));
  expect(withDup.map((e) => e.seq)).toEqual([1, 2]);
  const withNext = appendLiveEvent(withDup, ev(3, "c"));
  expect(withNext.map((e) => e.seq)).toEqual([1, 2, 3]);
});
