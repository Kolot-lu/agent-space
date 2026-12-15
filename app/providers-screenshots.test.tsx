/**
 * Visual review shots. Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs
 * (`KAS_SCREENSHOT_DIR=… nsh test providers-screenshots.test.tsx --target macos`); unset → skipped.
 */
import process from "process";
import { expect, open, test } from "nsh/test";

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

test("screenshots of provider card states for design review", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const lightStates = await open("./tests/test-providers-screenshots.tsx", {
    platform: "macos",
    width: 1440,
    height: 1100,
    colorScheme: "light",
  });
  await lightStates.waitFor("id:providers-screenshot-root");
  expect(lightStates.shows("id:shot-card-ready")).toBe(true);
  const first = await takeOrSkip(() =>
    lightStates.screenshot(`${SCREENSHOT_DIR}/provider-card-states-light.png`),
  );
  if (first === "skipped") {
    return;
  }

  const darkStates = await open("./tests/test-providers-screenshots.tsx", {
    platform: "macos",
    width: 1440,
    height: 1100,
    colorScheme: "dark",
  });
  await darkStates.waitFor("id:providers-screenshot-root");
  await darkStates.screenshot(`${SCREENSHOT_DIR}/provider-card-states-dark.png`);

  const firstRunLight = await open("./tests/test-providers.tsx", {
    platform: "macos",
    width: 1440,
    height: 1100,
    colorScheme: "light",
  });
  await firstRunLight.waitFor("id:providers-root");
  await firstRunLight.screenshot(`${SCREENSHOT_DIR}/first-run-connect-light.png`);

  const firstRunDark = await open("./tests/test-providers.tsx", {
    platform: "macos",
    width: 1440,
    height: 1100,
    colorScheme: "dark",
  });
  await firstRunDark.waitFor("id:providers-root");
  await firstRunDark.screenshot(`${SCREENSHOT_DIR}/first-run-connect-dark.png`);
});
