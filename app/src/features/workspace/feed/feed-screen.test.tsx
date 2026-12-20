import { expect, open, test } from "nsh/test";

function texts(app: { texts: () => unknown[] }): string[] {
  return app.texts().map((item) => String(item));
}

async function openFeed() {
  const app = await open("./feed-harness.tsx", {
    platform: "macos",
    width: 1100,
    height: 1000,
  });
  await app.waitUntil(() =>
    texts(app).some((text) => text.includes("Catalog search")),
  );
  return app;
}

test("initial load renders a report card and a status line in time order", async () => {
  const app = await openFeed();
  const joined = texts(app).join("\n");
  expect(joined.includes("Report · Catalog search")).toBe(true);
  expect(joined.includes("Catalog search is done. Next is Cart page.")).toBe(
    true,
  );
  expect(joined.indexOf("Please add catalog search.")).toBeLessThan(
    joined.indexOf("Report · Catalog search"),
  );
  expect(joined.indexOf("Report · Catalog search")).toBeLessThan(
    joined.indexOf("Catalog search is done. Next is Cart page."),
  );
  expect(joined.includes("asks before merges")).toBe(true);
});

test("live report_created and feed_appended add entries once", async () => {
  const app = await openFeed();
  await app.press("id:feed-harness-live");
  await app.waitUntil(() =>
    texts(app).some((text) => text.includes("Live report landed once.")),
  );
  const hits = texts(app).filter((text) =>
    text.includes("Live report landed once."),
  );
  expect(hits.length).toBe(1);
});

test("other-project feed events are ignored", async () => {
  const app = await openFeed();
  await app.press("id:feed-harness-other");
  await app.wait(50);
  expect(
    texts(app).some((text) => text.includes("other-project-status")),
  ).toBe(false);
});

test("Load older fetches the previous feed page", async () => {
  const app = await openFeed();
  await app.press("id:feed-harness-older");
  await app.waitFor("id:feed-load-older");
  expect(
    texts(app).some((text) => text.includes("oldest-status-line")),
  ).toBe(false);
  await app.press("id:feed-load-older");
  await app.waitUntil(() =>
    texts(app).some((text) => text.includes("oldest-status-line")),
  );
});

test("stopped banner Resume calls resumeAutonomy and hides after autonomy_changed", async () => {
  const app = await openFeed();
  await app.press("id:feed-harness-stop");
  await app.waitFor("id:feed-autonomy-banner");
  expect(
    texts(app).some((text) => text.includes("Autonomy stopped: paused by you")),
  ).toBe(true);
  await app.press("id:feed-autonomy-resume");
  await app.waitFor("id:feed-autonomy-banner", { state: "gone" });
});

test("Pause calls pauseAutonomy", async () => {
  const app = await openFeed();
  await app.press("id:feed-autonomy-menu");
  await app.press("text:Pause");
  await app.waitFor("id:feed-autonomy-banner");
});

test("feed load error shows Retry", async () => {
  const app = await open("./feed-harness-fail.tsx", {
    platform: "macos",
    width: 1100,
    height: 1000,
  });
  await app.waitFor("id:feed-load-error");
  expect(texts(app).some((text) => text.includes("feed unavailable"))).toBe(
    true,
  );
  await app.press("id:feed-harness-fail");
  await app.press("id:feed-load-retry");
  await app.waitUntil(() =>
    texts(app).some((text) => text.includes("Catalog search")),
  );
});
