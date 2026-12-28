import { expect, test } from "nsh/test";
import type { ProjectId } from "../../generated";
import {
  WAITING_AFTER_MS,
  nextEmbedTurn,
  searchModeLabel,
  semanticCardKind,
} from "./semantic-state";

const RUN = { state: "run" as const, threads: 2 };
const PAUSED = {
  state: "paused" as const,
  reason: { reason: "on_battery" as const },
};

test("semantic card kind follows switch, embedder, coverage and gate", () => {
  expect(
    semanticCardKind({
      enabled: false,
      embedder: { state: "ready" },
      vectorsEmbedded: 12800,
      vectorsTotal: 12800,
      gate: RUN,
    }),
  ).toBe("off");
  expect(
    semanticCardKind({
      enabled: true,
      embedder: { state: "downloading", done: 312, total: 610 },
      vectorsEmbedded: 0,
      vectorsTotal: 0,
      gate: RUN,
    }),
  ).toBe("downloading");
  expect(
    semanticCardKind({
      enabled: true,
      embedder: { state: "ready" },
      vectorsEmbedded: 4210,
      vectorsTotal: 12800,
      gate: RUN,
    }),
  ).toBe("indexing");
  expect(
    semanticCardKind({
      enabled: true,
      embedder: { state: "ready" },
      vectorsEmbedded: 4210,
      vectorsTotal: 12800,
      gate: PAUSED,
    }),
  ).toBe("paused");
  expect(
    semanticCardKind({
      enabled: true,
      embedder: { state: "ready" },
      vectorsEmbedded: 12800,
      vectorsTotal: 12800,
      gate: RUN,
    }),
  ).toBe("ready");
  expect(
    semanticCardKind({
      enabled: true,
      embedder: { state: "failed", reason: "network unreachable" },
      vectorsEmbedded: 0,
      vectorsTotal: 0,
      gate: RUN,
    }),
  ).toBe("failed");
});

test("a computer without a model is unavailable whatever the switch says", () => {
  for (const enabled of [true, false]) {
    expect(
      semanticCardKind({
        enabled,
        embedder: { state: "unavailable" },
        vectorsEmbedded: 0,
        vectorsTotal: 10,
        gate: null,
      }),
    ).toBe("unavailable");
  }
  expect(searchModeLabel("unavailable")).toBe("Keyword only");
});

test("search mode copy matches the design stats line", () => {
  expect(searchModeLabel("ready")).toBe("Meaning + keyword");
  expect(searchModeLabel("indexing")).toBe("Keyword (meaning partly ready)");
  expect(searchModeLabel("off")).toBe("Keyword only");
});

test("a project waits once only others have made progress for a while", () => {
  const mine = "a" as ProjectId;
  const other = "b" as ProjectId;
  let turn = nextEmbedTurn(null, mine, other, 1_000);
  expect(turn.waiting).toBe(false);
  turn = nextEmbedTurn(turn, mine, other, 999 + WAITING_AFTER_MS);
  expect(turn.waiting).toBe(false);
  turn = nextEmbedTurn(turn, mine, other, 1_000 + WAITING_AFTER_MS);
  expect(turn.waiting).toBe(true);
  turn = nextEmbedTurn(turn, mine, mine, 2_000 + WAITING_AFTER_MS);
  expect(turn.waiting).toBe(false);
  // Another shown project starts its own clock.
  expect(nextEmbedTurn(turn, other, mine, 90_000).waiting).toBe(false);
});

test("waiting yields to every other state", () => {
  const base = {
    enabled: true,
    embedder: { state: "ready" as const },
    vectorsEmbedded: 10,
    vectorsTotal: 20,
    gate: RUN,
    waiting: true,
  };
  expect(semanticCardKind(base)).toBe("waiting");
  expect(semanticCardKind({ ...base, gate: PAUSED })).toBe("paused");
  expect(semanticCardKind({ ...base, enabled: false })).toBe("off");
  expect(semanticCardKind({ ...base, vectorsEmbedded: 20 })).toBe("ready");
  expect(searchModeLabel("waiting")).toBe("Keyword (meaning partly ready)");
});
