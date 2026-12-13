import { expect, test } from "nsh/test";
import { SAMPLE_AGENTS } from "./sample-agents";
import { sortAgents } from "./sort-agents";

test("sortAgents pins coordinator first then workers by name", () => {
  const names = sortAgents(SAMPLE_AGENTS).map((a) => a.name);
  expect(names).toEqual(["coordinator", "backend", "frontend", "tests"]);
});
