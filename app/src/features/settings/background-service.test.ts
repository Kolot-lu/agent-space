import { expect, test } from "nsh/test";
import {
  serviceStatus,
  startedByLabel,
  uptimeLabel,
  workSummary,
  workTotal,
} from "./background-service";

test("started-by labels name the starter", () => {
  expect(startedByLabel({ startedBy: "app", startedAtMs: 0 })).toBe("This app");
  expect(startedByLabel({ startedBy: "service", startedAtMs: 0 })).toBe("System service");
  expect(startedByLabel({ startedBy: "manual", startedAtMs: 0 })).toBe("Terminal (kas serve)");
  expect(startedByLabel(null)).toBe("Unknown");
});

test("uptime reads in minutes and hours", () => {
  const start = 1_000_000;
  expect(uptimeLabel(start, start + 30_000)).toBe("under a minute");
  expect(uptimeLabel(start, start + 12 * 60_000)).toBe("12 min");
  expect(uptimeLabel(start, start + 120 * 60_000)).toBe("2 h");
  expect(uptimeLabel(start, start + 192 * 60_000)).toBe("3 h 12 min");
  expect(uptimeLabel(null, start)).toBe("unknown");
});

test("status follows the service state and the connection", () => {
  expect(serviceStatus("running", true).label).toBe("Running");
  expect(serviceStatus("running", false).label).toBe("Not running");
  expect(serviceStatus("stopped", false).label).toBe("Stopped");
  expect(serviceStatus("stopping", true).label).toBe("Stopping…");
  expect(serviceStatus("starting", false).label).toBe("Starting…");
});

test("the work summary names agents, commands and merges", () => {
  const none = {
    working_agents: 0,
    queued_starts: 0,
    waiting_for_limit: 0,
    commands: 0,
    merges: 0,
    updating: false,
  };
  expect(workSummary({ ...none, working_agents: 1 })).toBe("1 agent is working");
  expect(workSummary({ ...none, working_agents: 1, queued_starts: 1 })).toBe("2 agents are working");
  expect(workSummary({ ...none, working_agents: 2, commands: 1 })).toBe(
    "2 agents and 1 command are working",
  );
  expect(workSummary({ ...none, waiting_for_limit: 1, commands: 2, merges: 1 })).toBe(
    "1 agent, 2 commands and 1 merge are working",
  );
  expect(workSummary({ ...none, merges: 1 })).toBe("1 merge is working");
  expect(workSummary(none)).toBe("Work is in progress");
  expect(workSummary({ ...none, updating: true })).toBe("An update is being installed");
  expect(workSummary({ ...none, commands: 1, updating: true })).toBe(
    "1 command is working; an update is being installed",
  );
  expect(workTotal({ ...none, updating: true })).toBe(1);
  expect(workTotal({ ...none, working_agents: 1, commands: 2, merges: 1 })).toBe(4);
});
