/**
 * Interaction coverage for Settings › Data (fake daemon).
 */
import { expect, open, test } from "nsh/test";

test("Data settings table, keep-daily, backup and restore flows", async () => {
  const app = await open("./tests/test-data-default.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:data-settings");
  const texts = app.texts().join("\n");
  expect(texts).toContain("~/Library/Application Support/lu.kolot.kas");
  expect(texts).toContain("Database 48 MB");
  expect(texts).toContain("Before migration");
  expect(texts).toContain("Newer version");
  expect(texts).toContain("Today 09:00");

  await app.clear("id:data-keep-daily");
  await app.type("id:data-keep-daily", "0");
  await app.waitFor("id:data-keep-daily-error");

  await app.clear("id:data-keep-daily");
  await app.type("id:data-keep-daily", "14");
  await app.submit("id:data-keep-daily");
  await app.waitUntil(() => app.value("id:data-keep-daily") === "14");
  await app.waitFor("id:data-keep-daily-error", { state: "gone" });

  await app.press("id:data-backup-now");
  await app.waitFor("text:New");

  await app.press("id:data-backup-restore-kas-20261217-090000-daily-v9.db");
  await app.waitFor("id:data-restore-confirm");
  await app.press("id:data-restore-do");
  await app.waitFor("id:data-reconnected");
});

test("Data settings blocked restore and empty / error states", async () => {
  const blocked = await open("./tests/test-data-blocked.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await blocked.waitFor("id:data-restore-blocked");

  const empty = await open("./tests/test-data-empty.tsx", {
    platform: "macos",
    width: 1100,
    height: 700,
  });
  await empty.waitFor("id:data-backups-empty");

  const errored = await open("./tests/test-data-error.tsx", {
    platform: "macos",
    width: 1100,
    height: 700,
  });
  await errored.waitFor("id:data-load-error");

  const restarting = await open("./tests/test-data-restarting.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await restarting.waitFor("id:data-restore-overlay");
});
