/**
 * Visual review shots for the Models settings screen.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function takeOrSkip(shot: () => Promise<unknown>): Promise<"taken" | "skipped"> {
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

test("screenshots of Models settings and Coming soon grid", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const loading = await open("./tests/test-settings-loading.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await loading.waitFor("id:models-settings-loading");
  const first = await takeOrSkip(() =>
    loading.screenshot(`${SCREENSHOT_DIR}/models-loading-light.png`),
  );
  if (first === "skipped") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-settings.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:global-coordinator-effort");
    await app.press("id:global-coordinator-provider");
    await app.waitFor("id:global-coordinator-provider-coming-soon");
    expect(app.shows("id:global-coordinator-provider-option-codex")).toBe(true);
    await app.screenshot(`${SCREENSHOT_DIR}/models-coordinator-select-${scheme}.png`);
    await app.press("id:global-coordinator-provider");
    await app.press("id:global-worker-provider");
    await app.waitFor("id:global-worker-provider-coming-soon");
    expect(app.shows("id:global-worker-provider-option-copilot")).toBe(true);
    await app.screenshot(`${SCREENSHOT_DIR}/models-worker-select-${scheme}.png`);
    await app.press("id:global-worker-provider-option-cursor");
    await app.waitUntil(() =>
      app.texts().map((item) => String(item)).includes("gpt-5"),
    );
    await app.press("id:global-worker-model");
    await app.waitFor("id:global-worker-model-option-default[]");
    await app.screenshot(`${SCREENSHOT_DIR}/models-cursor-list-${scheme}.png`);
  }

  const scrolled = await open("./tests/test-provider-select-shot.tsx", {
    platform: "macos",
    width: 480,
    height: 640,
    colorScheme: "dark",
  });
  await scrolled.waitFor("id:shot-provider-coming-soon");
  expect(scrolled.shows("id:shot-provider-option-copilot")).toBe(true);
  await scrolled.screenshot(`${SCREENSHOT_DIR}/models-worker-select-scrolled-dark.png`);

  const firstRun = await open("./tests/test-providers.tsx", {
    platform: "macos",
    width: 1440,
    height: 1100,
    colorScheme: "light",
  });
  await firstRun.waitFor("id:providers-root");
  expect(firstRun.shows("id:provider-soon-codex")).toBe(true);
  await firstRun.screenshot(`${SCREENSHOT_DIR}/first-run-coming-soon-light.png`);

  for (const scheme of ["light", "dark"] as const) {
    const roles = await open("./tests/test-settings.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await roles.waitFor("id:settings-open-project");
    await roles.press("id:settings-open-project");
    await roles.waitFor("id:role-add");
    await roles.press("id:settings-seed-cursor-roles");
    await roles.waitFor("id:role-row-backend");
    await roles.waitUntil(() =>
      roles.texts().map((item) => String(item)).includes("Auto"),
    );
    expect(roles.texts().map((item) => String(item)).some((item) => item.includes("default[]"))).toBe(
      false,
    );
    await roles.screenshot(`${SCREENSHOT_DIR}/agents-roles-cursor-auto-${scheme}.png`);
  }
});
