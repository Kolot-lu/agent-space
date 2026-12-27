import process from "process";
import { expect, open, test } from "nsh/test";

test("read-only snapshots are listed with an eye and the read-only marker", async () => {
  const app = await open("./read-only-harness.tsx", { platform: "macos", width: 400, height: 500 });
  await app.waitFor("id:agent-read-only");
  expect(app.shows("id:agent-read-only-backend")).toBe(true);
  expect(app.shows("id:agent-read-only-infra")).toBe(true);
  const text = app.texts().join("\n");
  expect(text).toContain("backend");
  expect(text).toContain("read-only");
});

test("a read-only workspace is named as a copy and lists its snapshot", async () => {
  const app = await open("./read-only-copy-harness.tsx", { platform: "macos", width: 400, height: 500 });
  await app.waitFor("id:agent-read-only-backend");
  expect(app.shows("id:agent-details-read-only-copy")).toBe(true);
  expect(app.shows("id:agent-details-folder")).toBe(false);
  expect(app.texts().join("\n")).toContain("Read-only copy");
});

test("a read-only agent that released every snapshot says it holds no repository", async () => {
  const app = await open("./read-only-released-harness.tsx", { platform: "macos", width: 400, height: 500 });
  await app.waitFor("id:agent-details-read-only-copy");
  expect(app.texts().join("\n")).toContain("Holds no repository now");
  expect(app.shows("id:agent-read-only")).toBe(false);
});

/** Set `KAS_SCREENSHOT_DIR` to save PNGs. */
test("screenshots of read-only snapshots", async () => {
  const dir = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
  for (const scheme of dir === "" ? [] : (["light", "dark"] as const)) {
    const app = await open("./read-only-harness.tsx", {
      platform: "macos",
      width: 400,
      height: 400,
      colorScheme: scheme,
    });
    await app.waitFor("id:agent-read-only");
    await app.screenshot(`${dir}/agent-read-only-${scheme}.png`);
  }
});
