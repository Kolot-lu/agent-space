/**
 * Interaction coverage for Project › Storage, Resources summary and disk banners.
 */
import { expect, open, test } from "nsh/test";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app.texts().map((item) => String(item)).join("\n");
}

function commandLog(app: { texts: () => readonly unknown[] }): string {
  return (
    app.texts().map((item) => String(item)).find((item) => item.includes('"type"')) ??
    ""
  );
}

test("Storage normal, scanning and empty states render from a fake daemon", async () => {
  const normal = await open("./tests/test-storage-normal.tsx", {
    platform: "macos",
    width: 1280,
    height: 900,
  });
  await normal.waitFor("id:storage-total");
  const texts = joined(normal);
  expect(texts).toContain("In this project’s storage");
  expect(texts).toContain("Disk: 61 GB free of 460 GB");
  expect(texts).toContain("Free safe space");
  expect(texts).toContain("Needs your decision");
  expect(texts).toContain("worktrees/tests/catalog-fixtures");
  expect(texts).toContain("target/");
  expect(texts).toContain("Keep · unmerged commits");
  expect(texts).toContain("backend asks to remove");
  expect(normal.shows("id:storage-row-w1c")).toBe(true);
  expect(texts).not.toContain("Show in Finder");

  const scanning = await open("./tests/test-storage-scanning.tsx", {
    platform: "macos",
    width: 1100,
    height: 800,
  });
  await scanning.waitFor("id:storage-scanning");
  expect(joined(scanning)).toContain("Scanning…");
  expect(scanning.shows("id:storage-items")).toBe(false);

  const empty = await open("./tests/test-storage-empty.tsx", {
    platform: "macos",
    width: 1100,
    height: 800,
  });
  await empty.waitFor("id:storage-empty");
  expect(joined(empty)).toContain("Nothing stored yet.");
  expect(joined(empty)).toContain("Disk: 61 GB free of 460 GB");
});

test("Free safe space sends all_free and StorageChanged refetches", async () => {
  const app = await open("./tests/test-storage-normal.tsx", {
    platform: "macos",
    width: 1280,
    height: 900,
  });
  await app.waitFor("id:storage-free-safe");
  await app.press("id:storage-free-safe");
  await app.waitFor("id:storage-toast");
  expect(commandLog(app)).toContain('"request":"all_free"');
  expect(joined(app)).toContain("Freed");

  const refetch = await open("./tests/test-storage-refetch.tsx", {
    platform: "macos",
    width: 1280,
    height: 900,
  });
  await refetch.waitFor("id:storage-total");
  await refetch.press("id:storage-push-changed");
  await refetch.waitFor("id:storage-empty");
});

test("typed confirm sends confirmed true only after the name matches", async () => {
  const app = await open("./tests/test-storage-normal.tsx", {
    platform: "macos",
    width: 1280,
    height: 1000,
  });
  await app.waitFor("id:storage-remove-w1");
  await app.press("id:storage-remove-w1");
  await app.waitFor("id:storage-typed-input");
  await app.type("id:storage-typed-input", "wrong-name");
  await app.waitUntil(() => app.value("id:storage-typed-input") === "wrong-name");
  expect(commandLog(app)).not.toContain('"confirmed":true');

  await app.clear("id:storage-typed-input");
  await app.type("id:storage-typed-input", "catalog-fixtures");
  await app.waitUntil(
    () => app.value("id:storage-typed-input") === "catalog-fixtures",
  );
  await app.press("id:storage-typed-remove");
  await app.waitUntil(() => commandLog(app).includes('"confirmed":true'));
  expect(commandLog(app)).toContain('"item":"w1"');
});

test("ask Remove opens a confirm; Dismiss and Rescan send their commands", async () => {
  const app = await open("./tests/test-storage-normal.tsx", {
    platform: "macos",
    width: 1280,
    height: 1000,
  });
  await app.waitFor("id:storage-ask-remove-w3");
  await app.press("id:storage-ask-remove-w3");
  await app.waitFor("id:storage-confirm-w3");
  expect(app.shows("id:storage-typed-input")).toBe(false);
  await app.press("id:storage-confirm-cancel");
  await app.waitFor("id:storage-confirm-w3", { state: "gone" });

  await app.press("id:storage-ask-dismiss-a2");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"dismiss_storage_request"'),
  );
  await app.waitFor("id:storage-ask-a2", { state: "gone" });

  await app.press("id:storage-rescan");
  await app.waitUntil(() => commandLog(app).includes('"type":"rescan_storage"'));
});

test("change location rejects a relative path", async () => {
  const app = await open("./tests/test-storage-normal.tsx", {
    platform: "macos",
    width: 1280,
    height: 900,
  });
  await app.waitFor("id:storage-change-location");
  await app.press("id:storage-change-location");
  await app.waitFor("id:storage-location-input");
  await app.clear("id:storage-location-input");
  await app.type("id:storage-location-input", "kas-storage/shop-api");
  await app.press("id:storage-location-move");
  await app.waitFor("id:storage-location-error");
  expect(joined(app)).toContain("Use an absolute path");
});

test("Resources totals skip scanning projects", async () => {
  const app = await open("./tests/test-storage-resources.tsx", {
    platform: "macos",
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:resources-storage-title");
  await app.waitUntil(() => joined(app).includes("Scanning…"));
  const title = joined(app);
  expect(title).toContain("across 1 project");
  expect(title).toContain("disk");
  expect(title).toContain("Scanning…");
  expect(title).toContain("61 GB");
});

test("disk banner Open Storage opens that project's Storage tab", async () => {
  const app = await open("./tests/test-storage-nav-banner.tsx", {
    platform: "macos",
    width: 1280,
    height: 900,
  });
  await app.waitFor("id:storage-disk-open");
  await app.press("id:storage-disk-open");
  await app.waitFor("id:project-settings-nav-storage");
  await app.waitFor("id:storage-total");
  expect(joined(app)).toContain("In this project’s storage");
});

test("Resources storage row opens that project's Storage tab", async () => {
  const app = await open("./tests/test-storage-nav-resources.tsx", {
    platform: "macos",
    width: 1280,
    height: 900,
  });
  await app.waitFor("id:resources-storage-11111111-1111-4111-8111-111111111111");
  await app.press("id:resources-storage-11111111-1111-4111-8111-111111111111");
  await app.waitFor("id:project-settings-nav-storage");
  await app.waitFor("id:storage-total");
  expect(joined(app)).toContain("In this project’s storage");
});

test("disk banner levels render warn and pause, hide when ok", async () => {
  const ok = await open("./tests/test-storage-banner-ok.tsx", {
    platform: "macos",
    width: 900,
    height: 200,
  });
  await ok.waitFor("id:storage-harness");
  expect(ok.shows("id:storage-disk-banner")).toBe(false);

  const warn = await open("./tests/test-storage-banner-warn.tsx", {
    platform: "macos",
    width: 900,
    height: 200,
  });
  await warn.waitFor("id:storage-disk-banner");
  expect(joined(warn)).toContain("Disk almost full: 18 GB free.");

  const pause = await open("./tests/test-storage-banner-pause.tsx", {
    platform: "macos",
    width: 900,
    height: 200,
  });
  await pause.waitFor("id:storage-disk-banner");
  expect(joined(pause)).toContain("Disk full: 8 GB free.");
  expect(joined(pause)).toContain(
    "New agent workspaces are paused until 15 GB is free.",
  );
});
