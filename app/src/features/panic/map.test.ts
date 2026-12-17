import { expect, test } from "nsh/test";
import { SAMPLE_PROJECTS } from "../projects";
import { panicPreviewView, panicResultView } from "./map";

test("panicPreviewView resolves project names from the session list", () => {
  const shop = SAMPLE_PROJECTS[0]!;
  const landing = SAMPLE_PROJECTS[1]!;
  expect(
    panicPreviewView(
      {
        type: "panic_preview",
        running_commands: 2,
        queued_commands: 1,
        agents: ["a", "b"],
        projects: [shop.id, landing.id],
      },
      SAMPLE_PROJECTS,
    ),
  ).toEqual({
    runningCommands: 2,
    queuedCommands: 1,
    agentCount: 2,
    projectNames: [shop.name, landing.name],
  });
});

test("panicResultView maps wire report fields", () => {
  expect(
    panicResultView({
      type: "panic_report",
      killed_commands: 3,
      cancelled_commands: 2,
      paused_agents: ["a", "b", "c"],
      projects: [],
      failures: ["x"],
    }),
  ).toEqual({
    killedCommands: 3,
    cancelledCommands: 2,
    pausedAgents: 3,
    failures: ["x"],
  });
});
