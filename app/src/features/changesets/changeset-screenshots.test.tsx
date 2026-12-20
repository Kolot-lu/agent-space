/**
 * Review shots for onboarding, changeset review and the pending-changes badge.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";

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

  const topbar = await open("./changeset-shot-topbar.tsx", {
    platform: "macos",
    width: 1100,
    height: 240,
    colorScheme: "light",
  });
  await topbar.waitFor("id:top-bar-pending-changes");
  await topbar.screenshot(`${SCREENSHOT_DIR}/topbar-badge-light.png`);
});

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
