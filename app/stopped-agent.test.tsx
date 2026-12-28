import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const FIELD = "id:workspace-send-input";

async function openStopped(): Promise<App> {
  const app = await openHarness("./tests/test-stopped-agent.tsx");
  await app.waitFor("id:workspace-stopped");
  return app;
}

function sent(app: App): string[] {
  const line = screenTexts(app).find((t) => t.startsWith("sent:")) ?? "sent:";
  return line.slice("sent:".length).split(",").filter((item) => item !== "");
}

/** Only what changes the agent: the reads of the window are not of interest here. */
function actions(app: App): string[] {
  return sent(app).filter((item) => item === "resume_agent" || item.startsWith("send_input"));
}

test("a stopped or failed agent says why next to the field and starts again", async () => {
  const app = await openStopped();
  expect(screenTexts(app)).toContain("backend is stopped.");
  await app.press("id:stopped-harness-crash");
  expect(screenTexts(app)).toContain("backend failed: the provider did not answer");
  await app.press("id:workspace-start-again");
  await app.waitFor("id:workspace-stopped", { state: "gone" });
  expect(actions(app)).toEqual(["resume_agent"]);
});

test("the window of a stopped agent is not loaded again when the agent is saved again", async () => {
  const app = await openStopped();
  const before = sent(app);
  await app.press("id:stopped-harness-resave");
  await app.press("id:stopped-harness-resave");
  expect(sent(app)).toEqual(before);
});

test("sending to a stopped agent asks once, then starts it and sends", async () => {
  const app = await openStopped();
  await app.type(FIELD, "carry on");
  await app.press("id:workspace-send");
  expect(screenTexts(app)).toContain("Start backend and send?");
  expect(actions(app)).toEqual([]);
  await app.press("id:workspace-start-send");
  await app.waitUntil(() => actions(app).length === 2);
  expect(actions(app)).toEqual(["resume_agent", "send_input:carry on"]);
  expect(app.value(FIELD)).toBe("");
});

test("a failed start keeps the written message and sends nothing", async () => {
  const app = await openStopped();
  await app.press("id:stopped-harness-fail");
  await app.type(FIELD, "carry on");
  await app.press("id:workspace-send");
  await app.press("id:workspace-start-send");
  await app.waitFor("id:workspace-detail-error");
  expect(screenTexts(app)).toContain("no worktree for this agent");
  expect(app.value(FIELD)).toBe("carry on");
  expect(actions(app)).toEqual([]);
});

test("cancel or an edit withdraws the question and nothing is sent", async () => {
  const app = await openStopped();
  await app.type(FIELD, "carry on");
  await app.press("id:workspace-send");
  await app.press("id:workspace-start-cancel");
  expect(screenTexts(app)).toContain("backend is stopped.");
  await app.press("id:workspace-send");
  await app.type(FIELD, " please");
  expect(screenTexts(app)).toContain("backend is stopped.");
  expect(actions(app)).toEqual([]);
});

test("a paused agent says so next to the field and goes on with Continue", async () => {
  const app = await openStopped();
  await app.press("id:stopped-harness-pause");
  expect(screenTexts(app)).toContain("backend is paused. Write a message to continue.");
  expect(screenTexts(app).join()).toContain("Message to continue");
  await app.press("id:workspace-continue");
  await app.waitFor("id:workspace-stopped", { state: "gone" });
  expect(actions(app)).toEqual(["resume_agent"]);
});

test("offline, a paused agent cannot be continued", async () => {
  const app = await openStopped();
  await app.press("id:stopped-harness-pause");
  await app.press("id:stopped-harness-offline");
  expect(app.accessibility("id:workspace-continue")?.disabled).toBe(true);
});

test("a message to a paused agent is sent without a question", async () => {
  const app = await openStopped();
  await app.press("id:stopped-harness-pause");
  await app.type(FIELD, "carry on");
  await app.press("id:workspace-send");
  await app.waitUntil(() => actions(app).length === 1);
  expect(actions(app)).toEqual(["send_input:carry on"]);
});
