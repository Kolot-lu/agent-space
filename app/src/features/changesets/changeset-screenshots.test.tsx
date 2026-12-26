/**
 * Review shots for onboarding, changeset review and the pending-changes badge.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { HISTORY_PENDING_ID } from "./changeset-fixtures";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of onboarding, review and the pending badge", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const onboard = await open("./changeset-shot-onboard.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await onboard.waitFor("id:onboarding-start");
  await onboard.press("id:onboarding-start");
  await onboard.waitUntil(() =>
    appTexts(onboard).some((text) => text.includes("1 repo found")),
  );
  const saved = await saveShot(() =>
    onboard.screenshot(`${SCREENSHOT_DIR}/onboarding-detectors-light.png`),
  );
  if (!saved) {
    return;
  }

  const reviewLight = await open("./changeset-shot-review.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await reviewLight.waitFor("id:changeset-item-1");
  await reviewLight.screenshot(`${SCREENSHOT_DIR}/review-light.png`);

  const reviewDark = await open("./changeset-shot-review.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "dark",
  });
  await reviewDark.waitFor("id:changeset-item-1");
  await reviewDark.screenshot(`${SCREENSHOT_DIR}/review-dark.png`);

  for (const scheme of ["light", "dark"] as const) {
    const importShot = await open("./changeset-shot-import.tsx", {
      platform: "macos",
      width: 1100,
      height: 700,
      colorScheme: scheme,
    });
    await importShot.waitFor("id:changeset-item-0-mismatches");
    await importShot.screenshot(`${SCREENSHOT_DIR}/plan-import-${scheme}.png`);
  }

  const topbar = await open("./changeset-shot-topbar.tsx", {
    platform: "macos",
    width: 1100,
    height: 240,
    colorScheme: "light",
  });
  await topbar.waitFor("id:top-bar-pending-changes");
  await topbar.screenshot(`${SCREENSHOT_DIR}/topbar-badge-light.png`);

  await shotHistory("light", `${SCREENSHOT_DIR}/history-light.png`);
  await shotHistory("dark", `${SCREENSHOT_DIR}/history-dark.png`);
});

async function shotHistory(
  scheme: "light" | "dark",
  path: string,
): Promise<void> {
  const app = await open("./change-history-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: scheme,
  });
  await app.waitFor("id:project-settings-nav-history-badge");
  await app.waitFor(`id:change-history-row-${HISTORY_PENDING_ID}`);
  await app.press(`id:change-history-toggle-${HISTORY_PENDING_ID}`);
  await app.waitFor(`id:change-history-items-${HISTORY_PENDING_ID}`);
  await app.screenshot(path);
}

async function saveShot(shot: () => Promise<unknown>): Promise<boolean> {
  try {
    await shot();
    return true;
  } catch (err) {
    if (String(err).includes("real platform")) {
      return false;
    }
    throw err;
  }
}
