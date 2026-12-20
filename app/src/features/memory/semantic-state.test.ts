import { expect, test } from "nsh/test";
import { searchModeLabel, semanticCardKind } from "./semantic-state";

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

test("search mode copy matches the design stats line", () => {
  expect(searchModeLabel("ready")).toBe("Meaning + keyword");
  expect(searchModeLabel("indexing")).toBe("Keyword (meaning partly ready)");
  expect(searchModeLabel("off")).toBe("Keyword only");
});
