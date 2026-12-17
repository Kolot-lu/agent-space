import { expect, test } from "nsh/test";
import {
  formatAgentsPreviewLine,
  formatCommandsPreviewLine,
  formatPanicResultLine,
  isNothingToStop,
  panicCommandCount,
} from "./preview";

test("panicCommandCount sums running and queued", () => {
  expect(
    panicCommandCount({
      runningCommands: 2,
      queuedCommands: 3,
      agentCount: 1,
      projectNames: [],
    }),
  ).toBe(5);
});

test("isNothingToStop when empty", () => {
  expect(
    isNothingToStop({
      runningCommands: 0,
      queuedCommands: 0,
      agentCount: 0,
      projectNames: [],
    }),
  ).toBe(true);
  expect(
    isNothingToStop({
      runningCommands: 1,
      queuedCommands: 0,
      agentCount: 0,
      projectNames: ["shop-api"],
    }),
  ).toBe(false);
});

test("preview and result lines match the contract copy", () => {
  expect(
    formatCommandsPreviewLine({
      runningCommands: 3,
      queuedCommands: 2,
      agentCount: 5,
      projectNames: ["shop-api", "landing"],
    }),
  ).toBe("5 commands killed · shop-api, landing");
  expect(
    formatAgentsPreviewLine({
      runningCommands: 0,
      queuedCommands: 0,
      agentCount: 5,
      projectNames: [],
    }),
  ).toBe("5 agents paused · resume each one when ready");
  expect(
    formatPanicResultLine({
      killedCommands: 3,
      cancelledCommands: 2,
      pausedAgents: 3,
      failures: [],
    }),
  ).toBe("Stopped: 5 commands, 3 agents paused");
});
