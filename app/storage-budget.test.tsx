/** Build output block and budget input on Project › Storage. */
import { expect, open, test } from "nsh/test";

async function openStorage(view: string) {
  const app = await open(`./tests/test-storage-${view}.tsx`, {
    platform: "macos",
    width: 1280,
    height: 900,
  });
  await app.waitFor("id:storage-total");
  return app;
}

type App = Awaited<ReturnType<typeof openStorage>>;

function joined(app: App): string {
  return app.texts().map((item) => String(item)).join("\n");
}

function sent(app: App): string {
  return app.texts().map(String).find((item) => item.includes('"type"')) ?? "";
}

async function enter(app: App, text: string): Promise<void> {
  await app.clear("id:storage-budget-input");
  if (text !== "") {
    await app.type("id:storage-budget-input", text);
  }
  await app.press("id:storage-budget-save");
}

test("no build output, no block", async () => {
  const app = await openStorage("normal");
  expect(app.shows("id:storage-build-output")).toBe(false);
});

test("a default budget offers no reset and shows nothing freed", async () => {
  const app = await openStorage("build-default");
  await app.waitFor("id:storage-build-output");
  expect(joined(app)).toContain("30 GB of 92 GB (default budget)");
  expect(joined(app)).toContain("This project: 12 GB");
  expect(joined(app)).toContain("The budget is for the whole device");
  expect(app.shows("id:storage-budget-default")).toBe(false);
  expect(app.shows("id:storage-build-freed")).toBe(false);
  expect(app.shows("id:storage-build-over")).toBe(false);
});

test("a user budget shows the last cleanup and resets without bytes", async () => {
  const app = await openStorage("build-user");
  await app.waitFor("id:storage-build-freed");
  expect(joined(app)).toContain("30 GB of 40 GB");
  expect(joined(app)).toContain("Last freed 4.3 GB, 10 min ago");
  await app.press("id:storage-budget-default");
  await app.waitUntil(() => joined(app).includes("30 GB of 92 GB (default budget)"));
  expect(sent(app)).toContain('{"type":"set_build_budget"}');
});

test("use over budget is called out", async () => {
  const app = await openStorage("build-over");
  await app.waitFor("id:storage-build-over");
  expect(joined(app)).toContain("Over budget by 15 GB");
});

test("zero, empty and non-numbers are refused before sending", async () => {
  const app = await openStorage("build-user");
  await app.waitFor("id:storage-budget-input");
  for (const bad of ["0", "", "lots"]) {
    await enter(app, bad);
    await app.waitFor("id:storage-budget-error");
    expect(joined(app)).toContain("Enter a number of GB above zero.");
  }
  expect(sent(app)).not.toContain("set_build_budget");
});

test("saving sends bytes and refreshes the block", async () => {
  const app = await openStorage("build-user");
  await app.waitFor("id:storage-budget-input");
  await enter(app, "50");
  await app.waitUntil(() => joined(app).includes("30 GB of 50 GB"));
  expect(sent(app)).toContain(`"bytes":${50 * 1024 * 1024 * 1024}`);
});

test("the daemon's error is shown in full", async () => {
  const app = await openStorage("build-error");
  await app.waitFor("id:storage-budget-input");
  await enter(app, "50");
  await app.waitFor("id:storage-budget-error");
  expect(joined(app)).toContain("the budget could not be saved: settings are not available");
});
