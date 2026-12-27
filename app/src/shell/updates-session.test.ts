import { expect, test } from "nsh/test";
import type { DaemonClient, DaemonSource } from "../api";
import { createAppUpdater } from "../features/updates";
import { createUpdatesSession } from "./updates-session";

function setup(platform: string, source: DaemonSource | null, answer: "done" | "busy" = "done") {
  const sent: string[] = [];
  const client = {
    request: async (command: { type: string }) => {
      sent.push(command.type);
      if (answer === "busy") {
        return { status: "failure", error: { code: "busy", message: "busy" } };
      }
      return { status: "success", output: { type: "done" } };
    },
  } as unknown as DaemonClient;
  let before: () => Promise<void> = async () => undefined;
  const session = createUpdatesSession({ localClient: () => client, platform }, (beforeInstall) => {
    before = beforeInstall;
    return createAppUpdater({ beforeInstall });
  });
  session.daemonSource.set(source);
  return { sent, run: () => before() };
}

test("Windows with a bundled daemon stops it before the app installs", async () => {
  const { sent, run } = setup("windows", "bundled");
  await run();
  expect(sent).toEqual(["shutdown"]);
});

test("a busy bundled daemon cancels the install on Windows", async () => {
  const { run } = setup("windows", "bundled", "busy");
  let message = "";
  try {
    await run();
  } catch (error) {
    message = (error as Error).message;
  }
  expect(message).toContain("busy");
});

test("every other case leaves the daemon alone", async () => {
  for (const [platform, source] of [
    ["macos", "bundled"],
    ["linux", "bundled"],
    ["windows", "path"],
    ["windows", "env"],
    ["windows", null],
  ] as const) {
    const { sent, run } = setup(platform, source);
    await run();
    expect(sent).toEqual([]);
  }
});

test("an isolated instance offers no updates", () => {
  const deps = { localClient: () => null };
  expect(createUpdatesSession({ ...deps, isolated: true }).offered).toBe(false);
  expect(createUpdatesSession({ ...deps, isolated: false }).offered).toBe(true);
});
