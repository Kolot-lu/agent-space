/**
 * Visual review shots for Composer states.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { LONG_PASTE_MIN_LINES } from "./src/ui/composer/paste";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function takeOrSkip(
  shot: () => Promise<unknown>,
): Promise<"taken" | "skipped"> {
  try {
    await shot();
    return "taken";
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return "skipped";
    }
    throw error;
  }
}

test("screenshots of composer states light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const openShot = () =>
      open("./tests/test-composer-screenshots.tsx", {
        platform: "macos",
        width: 720,
        height: 560,
        colorScheme: scheme,
      });

    {
      const app = await openShot();
      await app.waitFor("id:shot-composer");
      const result = await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/composer-empty-${scheme}.png`),
      );
      if (result === "skipped") {
        return;
      }
    }

    {
      const app = await openShot();
      await app.waitFor("id:shot-composer");
      await app.press("id:shot-load-markdown");
      await app.waitUntil(() =>
        app
          .texts()
          .map(String)
          .some((t) => t.includes("bold") || t.includes("list") || t.includes("inline")),
      );
      await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/composer-markdown-${scheme}.png`),
      );
    }

    {
      const app = await openShot();
      await app.waitFor("id:shot-composer");
      await app.press("id:shot-smart-code");
      await app.waitFor("id:shot-composer-code-paste-note");
      await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/composer-code-paste-${scheme}.png`),
      );
    }

    {
      const app = await openShot();
      await app.waitFor("id:shot-composer");
      await app.press("id:shot-smart-long");
      await app.waitUntil(() =>
        app
          .texts()
          .map(String)
          .some((t) => t.includes(`Pasted ${LONG_PASTE_MIN_LINES} lines`)),
      );
      await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/composer-long-paste-${scheme}.png`),
      );
    }

    {
      const app = await openShot();
      await app.waitFor("id:shot-composer");
      await app.type("id:shot-composer", "draft while working");
      await app.waitUntil(() =>
        app
          .texts()
          .map(String)
          .some((t) => t.includes("draft while working")),
      );
      await app.press("id:shot-set-working");
      await app.waitFor("id:shot-stop");
      await app.waitUntil(() =>
        app
          .texts()
          .map(String)
          .some((t) =>
            t.includes("coordinator is working · Esc or Stop to interrupt"),
          ),
      );
      await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/composer-working-${scheme}.png`),
      );
    }
  }
});
