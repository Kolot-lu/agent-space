/**
 * Layout checks and review shots of the chat action cards (Read, Edit, Run, kas tools).
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs.
 */
import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("action cards show labels, description, stats and a collapsed long result", async () => {
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-action-cards.tsx", {
      platform: "macos",
      width: 720,
      height: 760,
      colorScheme: scheme,
    });
    await app.waitFor("id:action-cards-root");
    const texts = app.texts().map(String);
    for (const wanted of [
      "Read",
      "Edit",
      "Run the cart unit tests",
      "cargo test -p orders",
      "Set model for role",
      "List models",
      "Show result (220 lines)",
    ]) {
      expect(texts.some((t) => t.includes(wanted))).toBe(true);
    }
    expect(texts.some((t) => t.includes("case_100"))).toBe(false);
    expect(texts.some((t) => t.includes("mcp__kas"))).toBe(false);
    if (SCREENSHOT_DIR === "") {
      continue;
    }
    try {
      await app.screenshot(`${SCREENSHOT_DIR}/action-cards-${scheme}.png`);
    } catch (error) {
      if (!String(error).includes("real platform")) {
        throw error;
      }
      return;
    }
  }
});
