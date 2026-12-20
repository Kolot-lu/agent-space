import { expect, test } from "nsh/test";
import type { TaskContextView } from "../../generated";
import { SAMPLE_AGENTS } from "../workspace";
import {
  contextIntro,
  droppedCopy,
  firstLine,
  givenToCopy,
  isLongItem,
  sectionHeading,
  sectionTitle,
  sourceLabel,
} from "./task-detail-context";

const BACKEND = SAMPLE_AGENTS.find((agent) => agent.name === "backend")!;

test("source labels cover every pack source kind", () => {
  expect(sourceLabel({ type: "task", id: "t1" }, "task")).toBe("task spec");
  expect(sourceLabel({ type: "record", id: "r1" }, "rules")).toBe("rule");
  expect(sourceLabel({ type: "record", id: "r1" }, "records")).toBe(
    "memory record",
  );
  expect(sourceLabel({ type: "summary", path: "" }, "overview")).toBe(
    "project overview",
  );
  expect(
    sourceLabel({ type: "summary", path: "crates/catalog" }, "modules"),
  ).toBe("folder summary · crates/catalog");
  expect(
    sourceLabel(
      { type: "symbol", path: "src/lib.rs", qualified: "search::find" },
      "code_map",
    ),
  ).toBe("symbol · src/lib.rs::search::find");
  expect(sourceLabel({ type: "message", id: "m1" }, "messages")).toBe(
    "message",
  );
});

test("intro, given-to and dropped copy match the tab brief", () => {
  const snapshot: TaskContextView = {
    kind: "at_start",
    agent_id: BACKEND.id,
    delivered_at: 1_000,
    budget: 12_000,
    tokens: 9_400,
    sections: [],
    notes: [],
  };
  expect(contextIntro(snapshot)).toBe(
    "Exactly what the agent received when it started, in order. 9.4k tokens total.",
  );
  expect(givenToCopy(snapshot, [BACKEND], 1_000 + 2 * 3_600_000)).toBe(
    "given to backend · 2 h ago",
  );
  expect(
    contextIntro({ ...snapshot, kind: "live", agent_id: null, delivered_at: null }),
  ).toBe("Context now · built just now. 9.4k tokens total.");
  expect(droppedCopy(3)).toBe("+3 left out for budget");
  expect(droppedCopy(0)).toBe(null);
  expect(sectionTitle("code_map")).toBe("Code map");
  expect(sectionHeading("modules", 1)).toBe("Modules");
  expect(sectionHeading("modules", 2)).toBe("Modules (2)");
  expect(sectionHeading("rules", 5)).toBe("Rules (5)");
  expect(firstLine("one\ntwo")).toBe("one");
  expect(isLongItem("one\ntwo")).toBe(true);
});
