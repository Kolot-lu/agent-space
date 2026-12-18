/**
 * Visual review shots for provider limits UI.
 * Set `KAS_SCREENSHOT_DIR` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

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

const ALL_VIEWS = [
  {
    file: "./tests/test-limits-detail-known.tsx",
    wait: "agent-limit-banner",
    alsoWait: "activity-limit-6",
    name: "detail-known",
  },
  {
    file: "./tests/test-limits-detail-unknown.tsx",
    wait: "agent-limit-banner",
    alsoWait: "activity-limit-6",
    name: "detail-unknown",
  },
  {
    file: "./tests/test-limits-detail-error.tsx",
    wait: "agent-limit-resume",
    alsoWait: "activity-limit-6",
    name: "detail-error",
    clickResume: true,
  },
  {
    file: "./tests/test-limits-topbar-one.tsx",
    wait: "top-bar-limit-claude",
    alsoWait: "agent-limit-banner",
    name: "topbar-chip",
  },
] as const;

const ONLY = new Set(
  (process.env.KAS_SCREENSHOT_ONLY ?? "")
    .split(",")
    .map((s) => s.trim())
    .filter((s) => s !== ""),
);
const VIEWS =
  ONLY.size === 0
    ? ALL_VIEWS
    : ALL_VIEWS.filter((view) => ONLY.has(view.name));

const SIZES = [
  { width: 1440, height: 900, tag: "1440" },
  { width: 1100, height: 700, tag: "1100" },
] as const;

test("screenshots of provider limits in the real shell", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    for (const size of SIZES) {
      if (size.tag === "1100" && scheme === "dark") {
        continue;
      }
      for (const view of VIEWS) {
        if (size.tag === "1100" && view.name !== "detail-known") {
          continue;
        }
        const app = await open(view.file, {
          platform: "macos",
          width: size.width,
          height: size.height,
          colorScheme: scheme,
        });
        await app.waitFor(`id:${view.wait}`);
        if ("alsoWait" in view && view.alsoWait != null) {
          await app.waitFor(`id:${view.alsoWait}`);
        }
        if ("clickResume" in view && view.clickResume) {
          await app.press("id:agent-limit-resume");
          await app.waitFor("id:agent-limit-resume-error");
        }
        const result = await takeOrSkip(() =>
          app.screenshot(
            `${SCREENSHOT_DIR}/limits-${view.name}-${size.tag}-${scheme}.png`,
          ),
        );
        if (result === "skipped") {
          return;
        }
      }
    }
  }
});
