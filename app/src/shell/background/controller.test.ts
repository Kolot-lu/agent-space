import { expect, test } from "nsh/test";
import { NO_PENDING_WORK, type DaemonClient, type DaemonRunInfo } from "../../api";
import type { PendingWork } from "../../generated";
import { createBackgroundSession, type BackgroundDaemonOps } from "./controller";
import {
  APP_RUN,
  fakeDaemonOps,
  fakeDaemonState,
  fakeQuitApp,
  openFakeClient,
  type FakeDaemonState,
} from "./fake-quit";

function setup(
  state: FakeDaemonState,
  run: DaemonRunInfo | null = APP_RUN,
  ops: Partial<BackgroundDaemonOps> = {},
) {
  const app = fakeQuitApp();
  let client: DaemonClient | null = openFakeClient();
  let reconnects = 0;
  const background = createBackgroundSession({
    localClient: () => client,
    reconnect: async () => {
      reconnects += 1;
    },
    app,
    ops: { ...fakeDaemonOps(state), ...ops },
    appStartMs: 100_000,
  });
  if (run != null && client != null) {
    background.bindClient(client, run);
  }
  return {
    app,
    background,
    reconnects: () => reconnects,
    drop: () => {
      client = null;
    },
  };
}

const agentsWorking = (count: number) => ({
  work: { ...NO_PENDING_WORK, working_agents: count },
});

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 5));
}

test("quitting with nothing working stops the daemon, then quits", async () => {
  const state = fakeDaemonState();
  const { app, background } = setup(state);
  await background.requestQuit();
  expect(state.log).toEqual(["stop"]);
  expect(app.calls).toEqual(["quit"]);
  expect(background.quitDialog()).toBe(null);
});

test("quitting never stops a daemon the app did not start", async () => {
  const state = fakeDaemonState({ working: 2 });
  const { app, background } = setup(state, { startedBy: "manual", startedAtMs: 0 });
  await background.requestQuit();
  expect(state.log).toEqual([]);
  expect(app.calls).toEqual(["quit"]);
});

test("working agents open the dialog; cancel keeps the app", async () => {
  const state = fakeDaemonState({ working: 2 });
  const { app, background } = setup(state);
  await background.requestQuit();
  expect(background.quitDialog()).toEqual(agentsWorking(2));
  expect(app.calls).toEqual([]);
  await background.answerQuit("cancel", true);
  expect(background.quitDialog()).toBe(null);
  expect(app.calls).toEqual(["cancel"]);
  expect(state.log).toEqual([]);
});

test("keep running marks the daemon and quits; remember stores the choice", async () => {
  const state = fakeDaemonState({ working: 1 });
  const { app, background } = setup(state);
  await background.requestQuit();
  await background.answerQuit("keep", true);
  expect(state.log).toEqual(["save:keep", "keep:true"]);
  expect(app.calls).toEqual(["quit"]);
  expect(background.choice()).toBe("keep");
});

test("stop agents and quit forces the stop", async () => {
  const state = fakeDaemonState({ working: 3 });
  const { app, background } = setup(state);
  await background.requestQuit();
  await background.answerQuit("stop", false);
  expect(state.log).toEqual(["stop:force"]);
  expect(app.calls).toEqual(["quit"]);
});

test("a stored choice answers without the dialog", async () => {
  const kept = fakeDaemonState({ working: 1, choice: "keep" });
  const keep = setup(kept);
  await settle();
  await keep.background.requestQuit();
  expect(kept.log).toEqual(["keep:true"]);
  expect(keep.app.calls).toEqual(["quit"]);

  const stopped = fakeDaemonState({ working: 1, choice: "stop" });
  const stop = setup(stopped);
  await settle();
  await stop.background.requestQuit();
  expect(stopped.log).toEqual(["stop:force"]);
});

test("an agent that starts during an idle quit turns it into the question", async () => {
  const state = fakeDaemonState({ working: 0, stopAnswer: "busy" });
  const { app, background } = setup(state);
  await background.requestQuit();
  expect(state.log).toEqual(["stop"]);
  expect(background.quitDialog()).toEqual({ work: NO_PENDING_WORK });
  expect(app.calls).toEqual([]);
});

test("a daemon that is gone or failing never blocks the quit", async () => {
  const failing = fakeDaemonState({ working: 1, failing: true });
  const one = setup(failing);
  await one.background.requestQuit();
  await one.background.answerQuit("keep", false);
  expect(one.app.calls).toEqual(["quit"]);

  const gone = setup(fakeDaemonState({ working: 1 }));
  gone.drop();
  await gone.background.requestQuit();
  expect(gone.app.calls).toEqual(["quit"]);
});

test("stop service confirms when agents work, then shows stopped and starts again", async () => {
  const state = fakeDaemonState({ working: 2 });
  const { background, reconnects } = setup(state);
  await background.requestStopService();
  expect(background.stopConfirm()).toEqual(agentsWorking(2));
  expect(state.log).toEqual([]);
  await background.confirmStopService();
  expect(state.log).toEqual(["stop:force"]);
  expect(background.service()).toBe("stopped");
  expect(background.stopConfirm()).toBe(null);

  await background.startService();
  expect(reconnects()).toBe(1);
  expect(background.service()).toBe("starting");
  background.bindClient(openFakeClient(), APP_RUN);
  expect(background.service()).toBe("running");
});

test("stop service with nothing working stops at once; a failed start says why", async () => {
  const state = fakeDaemonState();
  const { background } = setup(state);
  await background.requestStopService();
  expect(state.log).toEqual(["stop"]);
  expect(background.service()).toBe("stopped");
  await background.startService();
  background.connectFailed("kas: not found");
  expect(background.service()).toBe("stopped");
  expect(background.error()).toBe("kas: not found");
});

test("a daemon found running before the app shows as background", async () => {
  const state = fakeDaemonState({ working: 2 });
  const { background } = setup(state, { startedBy: "app", startedAtMs: 10_000 });
  await settle();
  expect(background.attached()).toEqual({ sinceMs: 10_000, agents: 2 });
  expect(background.sidecar()).toBe(true);

  const fresh = setup(fakeDaemonState(), { startedBy: "app", startedAtMs: 101_000 });
  await settle();
  expect(fresh.background.attached()).toBe(null);
});

test("the Settings quit choice is stored and used by the next quit", async () => {
  const state = fakeDaemonState({ working: 1 });
  const { app, background } = setup(state);
  await settle();
  await background.setChoice("stop");
  expect(state.choice).toBe("stop");
  await background.requestQuit();
  expect(state.log).toEqual(["save:stop", "stop:force"]);
  expect(app.calls).toEqual(["quit"]);
});

test("a running command alone asks before quitting and before stopping", async () => {
  const state = fakeDaemonState({ commands: 1 });
  const { app, background } = setup(state);
  await background.requestQuit();
  expect(background.quitDialog()).toEqual({ work: { ...NO_PENDING_WORK, commands: 1 } });
  expect(state.log).toEqual([]);
  expect(app.calls).toEqual([]);
  await background.answerQuit("cancel", false);

  await background.requestStopService();
  expect(background.stopConfirm()).toEqual({ work: { ...NO_PENDING_WORK, commands: 1 } });
  expect(state.log).toEqual([]);
});

test("a second quit request while the first is deciding starts nothing", async () => {
  const state = fakeDaemonState();
  let release: (work: PendingWork) => void = () => undefined;
  const gate = new Promise<PendingWork>((resolve) => {
    release = resolve;
  });
  const { app, background } = setup(state, APP_RUN, { pendingWork: () => gate });
  const first = background.requestQuit();
  await background.requestQuit();
  release(NO_PENDING_WORK);
  await first;
  expect(state.log).toEqual(["stop"]);
  expect(app.calls).toEqual(["quit"]);
});
