/**
 * Review shots of the Changes page: sidebar badge, a failed import with its reason, repo
 * access items — light and dark. Set `KAS_SCREENSHOT_DIR` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SCHEMES = ["light", "dark"] as const;

test("screenshots of the Changes page", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of SCHEMES) {
    const app = await open("./tests/test-changes-page.tsx", {
      platform: "macos",
      width: 1280,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:workspace-nav-changes-count");
    await app.press("id:workspace-nav-changes");
    await app.waitFor("id:changeset-item-0-error");
    try {
      await app.screenshot(`${DIR}/changes-page-failed-item-${scheme}.png`);
    } catch (error) {
      if (String(error).includes("real platform")) {
        return;
      }
      throw error;
    }
    await app.press("id:changes-page-item-aaaaaaaa-aaaa-4aaa-8aaa-0000000000d2");
    await app.waitFor("id:changeset-item-2-approve");
    await app.screenshot(`${DIR}/changes-page-repo-access-${scheme}.png`);
  }
});
