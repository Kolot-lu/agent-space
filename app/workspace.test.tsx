import { expect, open, test } from "nsh/test";

test("sidebar pins coordinator first and shows status labels", async () => {
  const app = await open("./test-workspace-static.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("shop-api");
  expect(texts.some((t) => /agents/i.test(t))).toBe(true);
  expect(texts).toContain("Feed");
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
  expect(texts).toContain("Running");
  expect(texts).toContain("coordinator");
});

test("sidebar header shows the mark and product name", async () => {
  const app = await open("./test-workspace-static.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  expect(app.shows("id:workspace-brand")).toBe(true);
  expect(app.shows("id:workspace-mark")).toBe(true);
  expect(app.shows("id:workspace-wordmark")).toBe(true);
  expect(app.texts().map((t) => String(t))).toContain("Kolot Agent Space");
  expect(app.accessibility("id:workspace-brand")?.label).toBe("Kolot Agent Space");
});

test("status pills render an icon and a label", async () => {
  const app = await open("./test-workspace-static.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  expect(app.shows("id:workspace-detail-status")).toBe(true);
  expect(app.shows("id:workspace-detail-status-icon")).toBe(true);
  expect(app.texts().map((t) => String(t))).toContain("Running");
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
  await app.waitFor("id:workspace-nav-feed");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:workspace-send-input");
  await app.type("id:workspace-send-input", "hello workers");
  await app.press("id:workspace-send");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("|hello workers")),
  );
  const sendLog = app.texts().map((t) => String(t)).find((t) => t.includes("|hello workers"));
  expect(sendLog).toBeTruthy();
  expect(sendLog).toContain("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa|hello workers");
});

test("live agent_saved event updates the sidebar row", async () => {
  const app = await open("./test-workspace.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.press("id:workspace-sim-running");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:workspace-detail-status");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).includes("Running"),
  );
  expect(app.texts().map((t) => String(t))).toContain("frontend");
  expect(app.texts().map((t) => String(t))).toContain("Running");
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

test("Feed with no coordinator shows empty state and sends SendToCoordinator", async () => {
  const app = await open("./test-feed.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:feed-empty");
  expect(app.texts().map((t) => String(t))).toContain(
    "Send a message to start the coordinator",
  );
  await app.type("id:feed-composer", "start please");
  await app.press("id:feed-send");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("|start please")),
  );
  const log = app.texts().map((t) => String(t)).find((t) => t.includes("|start please"));
  expect(log).toContain("11111111-1111-4111-8111-111111111111|start please");
});

test("Feed with coordinator shows its activity stream", async () => {
  const app = await open("./test-feed.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:feed-harness-load-coord");
  await app.press("id:feed-harness-load-coord");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).includes("coord-stream-hello"),
  );
  expect(app.texts().map((t) => String(t))).toContain("coord-stream-hello");
});

test("permissions inbox lists pending, answers with option_id, removes on saved", async () => {
  const app = await open("./test-permissions.tsx", {
    platform: "macos",
    width: 1200,
    height: 800,
  });
  await app.waitFor("id:needs-you-list");
  expect(
    app.texts().map((t) => String(t)).some((t) => /needs you · 2/i.test(t)),
  ).toBe(true);
  expect(app.texts().map((t) => String(t)).some((t) => t.includes("rm -rf dist"))).toBe(
    true,
  );
  await app.press("id:needs-you-item-perm-1 >> id:permission-option-opt-once");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("perm-1|opt-once")),
  );
  expect(
    app.texts().map((t) => String(t)).find((t) => t.includes("perm-1|opt-once")),
  ).toBeTruthy();
  await app.press("id:perm-push-answered");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => /needs you · 1/i.test(t)),
  );
  await app.press("id:perm-push-live");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("curl example.com")),
  );
  await app.press("id:perm-push-dup");
  await app.waitUntil(() => true);
  const titles = app.texts().map((t) => String(t)).filter((t) => t.includes("rm -rf dist"));
  expect(titles.length).toBeLessThanOrEqual(2);
});

test("PermissionBar shows 1 of N for agent with several requests", async () => {
  const app = await open("./test-permissions.tsx", {
    platform: "macos",
    width: 1200,
    height: 800,
  });
  await app.waitFor("id:needs-you-list");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:permission-bar-position");
  expect(app.texts().map((t) => String(t))).toContain("1 of 2");
});

test("Feed without coordinator sends Full auto as permission_mode", async () => {
  const app = await open("./test-permission-mode.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:feed-permission-mode-control-auto");
  await app.press("id:feed-permission-mode-control-auto");
  await app.type("id:feed-composer", "go auto");
  await app.press("id:feed-send");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("|go auto|auto")),
  );
  expect(
    app.texts().map((t) => String(t)).some((t) => t.includes("|go auto|auto")),
  ).toBe(true);
});

test("Feed without coordinator omits permission_mode for default Ask me", async () => {
  const app = await open("./test-permission-mode.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:feed-composer");
  await app.type("id:feed-composer", "start default");
  await app.press("id:feed-send");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("|start default")),
  );
  const log = app
    .texts()
    .map((t) => String(t))
    .find((t) => t.includes("|start default"));
  expect(log).toBeTruthy();
  expect(log).not.toContain("|start default|");
});

test("Feed with coordinator sends set_permission_mode and updates on agent_saved", async () => {
  const app = await open("./test-permission-mode.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:perm-mode-load-workers");
  await app.press("id:perm-mode-load-workers");
  await app.waitFor("id:feed-permission-mode-control-auto");
  await app.press("id:feed-permission-mode-control-auto");
  await app.waitUntil(() =>
    app
      .texts()
      .map((t) => String(t))
      .some((t) => t.includes("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb|auto")),
  );
  expect(
    app
      .texts()
      .map((t) => String(t))
      .some((t) => t.includes("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb|auto")),
  ).toBe(true);
  await app.waitUntil(() => {
    const texts = app.texts().map((t) => String(t));
    return texts.includes("Full auto");
  });
});

test("Feed set_permission_mode failure keeps old value and shows error", async () => {
  const app = await open("./test-permission-mode.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:perm-mode-load-workers");
  await app.press("id:perm-mode-load-workers");
  await app.waitFor("id:perm-mode-fail-next");
  await app.press("id:perm-mode-fail-next");
  await app.waitFor("id:feed-permission-mode-control-auto");
  await app.press("id:feed-permission-mode-control-auto");
  await app.waitFor("id:feed-permission-mode-error");
  expect(app.texts().map((t) => String(t))).toContain(
    "permission mode update failed",
  );
  expect(app.texts().map((t) => String(t))).toContain("Ask me");
});

test("agent detail shows permission mode for running and hides for stopped", async () => {
  const app = await open("./test-permission-mode.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:perm-mode-load-workers");
  await app.press("id:perm-mode-load-workers");
  await app.waitFor("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:agent-permission-mode-control-auto");
  await app.press("id:agent-permission-mode-control-auto");
  await app.waitUntil(() =>
    app
      .texts()
      .map((t) => String(t))
      .some((t) => t.includes("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa|auto")),
  );
  expect(
    app
      .texts()
      .map((t) => String(t))
      .some((t) => t.includes("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa|auto")),
  ).toBe(true);
  await app.waitFor("id:agent-permission-mode");
  await app.press("id:workspace-stop");
  await app.waitFor("id:agent-permission-mode", { state: "gone" });
  expect(app.shows("id:agent-permission-mode")).toBe(false);
});

test("tasks board loads columns and moves a card on task_saved", async () => {
  const app = await open("./test-tasks-messages.tsx", {
    platform: "macos",
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  await app.waitFor("id:tasks-column-todo");
  await app.waitFor("id:task-card-11111111-1111-4111-8111-111111111101");
  const before = app.texts().map((t) => String(t));
  expect(before).toContain("Orders search");
  expect(before).toContain("Checkout UI");
  expect(before).toContain("Todo");
  expect(before).toContain("In progress");
  await app.press("id:tasks-sim-progress");
  await app.waitUntil(() => {
    const texts = app.texts().map((t) => String(t));
    return (
      texts.includes("Orders search") &&
      app.shows("id:tasks-column-todo-count")
    );
  });
  expect(app.shows("id:task-card-11111111-1111-4111-8111-111111111101")).toBe(
    true,
  );
  expect(app.texts().map((t) => String(t))).toContain("Orders search");
});

test("messages timeline loads and prepends message_saved", async () => {
  const app = await open("./test-tasks-messages.tsx", {
    platform: "macos",
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-messages");
  await app.press("id:workspace-nav-messages");
  await app.waitFor("id:messages-list");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).includes("Currency is required"),
  );
  await app.press("id:messages-sim-push");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).includes("Fresh note"),
  );
  const texts = app.texts().map((t) => String(t));
  const freshAt = texts.indexOf("Fresh note");
  const currencyAt = texts.indexOf("Currency is required");
  expect(freshAt).toBeGreaterThan(-1);
  expect(currencyAt).toBeGreaterThan(-1);
  expect(freshAt).toBeLessThan(currencyAt);
});

test("messages agent filter hides other agents", async () => {
  const app = await open("./test-tasks-messages.tsx", {
    platform: "macos",
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-messages");
  await app.press("id:workspace-nav-messages");
  await app.waitFor("id:messages-agent-filter");
  const testsId = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
  await app.waitFor(`id:messages-agent-filter-${testsId}`);
  await app.press(`id:messages-agent-filter-${testsId}`);
  await app.waitFor("id:messages-filter-empty");
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("No messages match these filters.");
  expect(texts).not.toContain("Currency is required");
  expect(texts).not.toContain("Is currency required?");
});

test("sidebar switches Tasks and Messages and updates Tasks count", async () => {
  const app = await open("./test-tasks-messages.tsx", {
    platform: "macos",
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).some((t) => t.includes("Tasks · 2")),
  );
  expect(
    app.texts().map((t) => String(t)).some((t) => t.includes("Tasks · 2")),
  ).toBe(true);
  await app.press("id:workspace-nav-messages");
  await app.waitFor("id:messages-screen");
  expect(app.shows("id:messages-list")).toBe(true);
  await app.press("id:workspace-nav-feed");
  await app.waitFor("id:workspace-nav-feed");
});

test("agents group expands and collapses; row selects agent", async () => {
  const app = await open("./test-agent-nav.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-agent-list");
  expect(app.texts().map((t) => String(t))).toContain("backend");
  await app.press("id:workspace-agents-toggle");
  await app.waitFor("id:workspace-agents-collapsed-count");
  expect(app.shows("id:workspace-agent-list")).toBe(false);
  expect(app.shows("id:workspace-agents-collapsed-count")).toBe(true);
  await app.press("id:workspace-agents-toggle");
  await app.waitFor("id:workspace-agent-list");
  expect(app.shows("id:workspace-agents-collapsed-count")).toBe(false);
  await app.waitFor("id:agent-nav-selected-feed");
  await app.press("id:workspace-agent-cccccccc-cccc-4ccc-8ccc-cccccccccccc");
  await app.waitFor("id:agent-nav-selected-backend");
});

test("Cmd+K opens switcher; typing filters; Enter selects; Esc closes", async () => {
  const app = await open("./test-agent-nav.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:agent-nav-root");
  await app.waitFor("id:agent-nav-selected-feed");
  await app.keyboard.press("mod+k");
  await app.waitFor("id:quick-switcher");
  expect(app.texts().map((t) => String(t))).toContain("Feed");
  expect(app.texts().map((t) => String(t))).toContain("coordinator");
  await app.keyboard.press("f");
  await app.keyboard.press("r");
  await app.keyboard.press("o");
  await app.keyboard.press("n");
  await app.keyboard.press("t");
  await app.waitUntil(() =>
    app.texts().map((t) => String(t)).includes("frontend"),
  );
  await app.keyboard.press("enter");
  await app.waitFor("id:quick-switcher", { state: "gone" });
  await app.waitFor("id:agent-nav-selected-frontend");
  await app.keyboard.press("mod+k");
  await app.waitFor("id:quick-switcher");
  await app.keyboard.press("escape");
  await app.waitFor("id:quick-switcher", { state: "gone" });
});

test("Cmd+2 selects the second agent", async () => {
  const app = await open("./test-agent-nav.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:agent-nav-root");
  await app.waitFor("id:agent-nav-selected-feed");
  await app.keyboard.press("mod+2");
  await app.waitFor("id:agent-nav-selected-backend");
});
