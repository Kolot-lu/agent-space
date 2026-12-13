import { expect, test } from "nsh/test";
import type { Agent } from "../../generated";
import { SAMPLE_AGENTS } from "../workspace/sample-agents";
import { resolveNthAgent } from "./nth-agent";

test("resolveNthAgent returns 1..9 in sidebar order", () => {
  const first = resolveNthAgent(SAMPLE_AGENTS, 1);
  const second = resolveNthAgent(SAMPLE_AGENTS, 2);
  const third = resolveNthAgent(SAMPLE_AGENTS, 3);
  const fourth = resolveNthAgent(SAMPLE_AGENTS, 4);
  expect(first?.name).toBe("coordinator");
  expect(second?.name).toBe("backend");
  expect(third?.name).toBe("frontend");
  expect(fourth?.name).toBe("tests");
});

test("resolveNthAgent returns null out of range", () => {
  expect(resolveNthAgent(SAMPLE_AGENTS, 0)).toBe(null);
  expect(resolveNthAgent(SAMPLE_AGENTS, 5)).toBe(null);
  expect(resolveNthAgent(SAMPLE_AGENTS, 9)).toBe(null);
  expect(resolveNthAgent([], 1)).toBe(null);
  expect(resolveNthAgent(SAMPLE_AGENTS, 1.5)).toBe(null);
});

test("resolveNthAgent ignores unsorted input order", () => {
  const shuffled: Agent[] = [
    SAMPLE_AGENTS[0]!,
    SAMPLE_AGENTS[3]!,
    SAMPLE_AGENTS[1]!,
    SAMPLE_AGENTS[2]!,
  ];
  expect(resolveNthAgent(shuffled, 1)?.name).toBe("coordinator");
  expect(resolveNthAgent(shuffled, 2)?.name).toBe("backend");
});
