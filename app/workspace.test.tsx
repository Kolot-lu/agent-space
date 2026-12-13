import { expect, open, test } from "nsh/test";

test("sidebar pins coordinator first and shows status labels", async () => {
  const app = await open("./test-workspace-static.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("shop-api");
  expect(texts).toContain("AGENTS");
  expect(texts).toContain("coordinator");
  expect(texts).toContain("backend");
  expect(texts).toContain("frontend");
  expect(texts).toContain("tests");
  const coordinatorAt = texts.indexOf("coordinator");
  const backendAt = texts.indexOf("backend");
  const frontendAt = texts.indexOf("frontend");
  expect(coordinatorAt).toBeGreaterThan(-1);
  expect(coordinatorAt).toBeLessThan(backendAt);
  expect(backendAt).toBeLessThan(frontendAt);
  expect(texts).toContain("running");
  expect(texts).toContain("permission");
  expect(texts).toContain("paused");
  expect(texts).toContain("Running");
  expect(texts).toContain("coordinator");
});

test("empty agents list shows empty state", async () => {
  const app = await open("./test-workspace-empty.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  expect(app.texts().map((t) => String(t))).toContain("No agents yet");
});

test("paused agent enables Resume and disables Pause", async () => {
  const app = await open("./test-workspace-paused.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  expect(app.enabled("id:workspace-resume")).toBe(true);
  expect(app.enabled("id:workspace-pause")).toBe(false);
  expect(app.enabled("id:workspace-stop")).toBe(true);
  expect(app.texts().map((t) => String(t))).toContain("Paused");
});

test("running coordinator enables Pause and disables Resume", async () => {
  const app = await open("./test-workspace-static.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  expect(app.enabled("id:workspace-pause")).toBe(true);
  expect(app.enabled("id:workspace-resume")).toBe(false);
});

test("send calls SendInput with the typed text", async () => {
  const app = await open("./test-workspace.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-send-input");
  await app.type("id:workspace-send-input", "hello workers");
  await app.press("id:workspace-send");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("|hello workers")),
  );
  const sendLog = app.texts().map((t) => String(t)).find((t) => t.includes("|hello workers"));
  expect(sendLog).toBeTruthy();
  expect(sendLog).toContain("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb|hello workers");
});

test("live agent_saved event updates the sidebar row", async () => {
  const app = await open("./test-workspace.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("text:permission");
  await app.press("id:workspace-sim-running");
  await app.waitUntil(() => {
    const texts = app.texts().map((t) => String(t));
    return texts.filter((t) => t === "permission").length === 0;
  });
  expect(app.texts().map((t) => String(t))).toContain("frontend");
  expect(app.texts().map((t) => String(t))).toContain("running");
});

test("not implemented TailEvents shows quiet history note", async () => {
  const app = await open("./test-workspace.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-activity-unavailable");
  expect(app.texts().map((t) => String(t))).toContain(
    "Activity history isn't available from this daemon yet",
  );
});

test("history and live merge keep order without duplicates", async () => {
  const app = await open("./test-workspace-activity.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:activity-push-early");
  await app.press("id:activity-push-early");
  await app.waitUntil(() => {
    const texts = app.texts().map((t) => String(t));
    return texts.includes("history-two") && texts.includes("live-before-history");
  });
  const texts = app.texts().map((t) => String(t));
  const historyAt = texts.indexOf("history-two");
  const liveAt = texts.indexOf("live-before-history");
  expect(historyAt).toBeGreaterThan(-1);
  expect(liveAt).toBeGreaterThan(historyAt);
  expect(texts.filter((t) => t === "history-two")).toHaveLength(1);
  expect(texts.filter((t) => t === "live-before-history")).toHaveLength(1);

  await app.press("id:activity-push-after");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("Read src")),
  );
  const after = app.texts().map((t) => String(t));
  expect(after.some((t) => t.includes("Read src"))).toBe(true);
  expect(after.some((t) => t === "ok" || t.includes("ok"))).toBe(true);
  expect(after.some((t) => t.includes("file ok"))).toBe(true);

  await app.press("id:activity-push-dup");
  await app.waitUntil(() => true);
  expect(
    app.texts().map((t) => String(t)).filter((t) => t === "history-two"),
  ).toHaveLength(1);
});

test("unread badge shows count for recipient agent", async () => {
  const app = await open("./test-workspace-activity.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitUntil(() => {
    const texts = app.texts().map((t) => String(t));
    const coordinatorAt = texts.indexOf("coordinator");
    return coordinatorAt >= 0 && texts[coordinatorAt + 1] === "2";
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts[texts.indexOf("coordinator") + 1]).toBe("2");
});

test("every AgentEventKind renders identifiable content", async () => {
  const app = await open("./test-workspace-kinds.tsx", {
    platform: "macos",
    width: 720,
    height: 640,
  });
  await app.waitFor("id:kinds-log");
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("Started");
  expect(texts.some((t) => t.includes("Hello world"))).toBe(true);
  expect(texts.some((t) => t.includes("thinking"))).toBe(true);
  expect(texts.some((t) => t.includes("Read file"))).toBe(true);
  expect(texts.some((t) => t.includes("ok body") || t === "ok")).toBe(true);
  expect(texts.some((t) => t.includes("Ship UI"))).toBe(true);
  expect(texts).toContain("Permission");
  expect(texts.some((t) => t.includes("perm-1"))).toBe(true);
  expect(texts.some((t) => t.includes("usage"))).toBe(true);
  expect(texts.some((t) => t.includes("Turn finished"))).toBe(true);
  expect(texts).toContain("boom");
  expect(texts.some((t) => t.includes("Exited"))).toBe(true);
});

test("sidebar with 30 agents uses Scroll and lists the last worker", async () => {
  const app = await open("./test-workspace-many-agents.tsx", {
    platform: "macos",
    width: 400,
    height: 320,
  });
  await app.waitFor("id:workspace-agent-list");
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("coordinator");
  expect(texts).toContain("worker-30");
});
