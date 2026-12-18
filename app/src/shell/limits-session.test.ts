import { expect, test } from "nsh/test";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import {
  SAMPLE_LIMIT_CLAUDE_WINDOW,
  SAMPLE_LIMIT_CURSOR_RATE,
} from "../features/workspace/sample-limits";
import { createLimitsSession } from "./limits-session";

test("createLimitsSession seed and firstAgentId", () => {
  const session = createLimitsSession();
  expect(session.limits()).toEqual([]);
  expect(session.firstAgentId("claude")).toBe(null);
  session.seed([SAMPLE_LIMIT_CLAUDE_WINDOW, SAMPLE_LIMIT_CURSOR_RATE]);
  expect(session.limits()).toHaveLength(2);
  expect(session.firstAgentId("claude")).toBe(SAMPLE_AGENTS[2]!.id);
  expect(session.firstAgentId("cursor")).toBe(SAMPLE_AGENTS[0]!.id);
  expect(session.firstAgentId("missing")).toBe(null);
  session.seed([]);
  expect(session.limits()).toEqual([]);
  session.dispose();
});
