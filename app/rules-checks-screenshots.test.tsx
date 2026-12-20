/**
 * Visual review shots for rule checks.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SHOT_TIMEOUT = 60_000;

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

async function openRules(scheme: "light" | "dark") {
  return open("./tests/test-rules.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: scheme,
  });
}

async function openChecksSheet(
  app: Awaited<ReturnType<typeof openRules>>,
): Promise<void> {
  await app.waitFor("Use thiserror in libraries, anyhow only in the daemon");
  await app.press("Use thiserror in libraries, anyhow only in the daemon");
  await app.waitFor("id:rules-edit-checks");
  await app.press("id:rules-edit-checks");
  await app.waitFor("id:rules-check-row-1");
  await app.press("id:rules-checks-add");
  await app.waitFor("id:rules-check-kind-2");
  await app.press("id:rules-check-kind-2");
  await app.waitFor("id:rules-check-kind-2-option-daemon");
  await app.press("id:rules-check-kind-2-option-daemon");
  await app.waitFor("id:rules-check-daemon-2");
  await app.type("id:rules-check-ref-1", "missing.toml");
  await app.press("id:rules-checks-save");
  await app.waitFor("id:rules-checks-error");
}

test(
  "screenshot: inspector with two checks",
  async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openRules("light");
    await app.waitFor("Use thiserror in libraries, anyhow only in the daemon");
    await app.press("Use thiserror in libraries, anyhow only in the daemon");
    await app.waitFor("id:rules-enforced-list");
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/inspector-two-checks-light.png`),
    );
  },
  SHOT_TIMEOUT,
);

test(
  "screenshot: inspector advice state",
  async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openRules("light");
    await app.waitFor("Never log request bodies under /payments");
    await app.press("Never log request bodies under /payments");
    await app.waitFor("id:rules-advice-only");
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/inspector-advice-light.png`),
    );
  },
  SHOT_TIMEOUT,
);

test(
  "screenshot: edit checks sheet with error, light",
  async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openRules("light");
    await openChecksSheet(app);
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/edit-checks-error-light.png`),
    );
  },
  SHOT_TIMEOUT,
);

test(
  "screenshot: edit checks sheet with error, dark",
  async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openRules("dark");
    await openChecksSheet(app);
    await app.setColorScheme("dark");
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/edit-checks-error-dark.png`),
    );
  },
  SHOT_TIMEOUT,
);

test(
  "screenshot: stale tab with a dead check",
  async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openRules("light");
    await app.waitFor("id:rules-tabs-stale");
    await app.press("id:rules-tabs-stale");
    await app.waitFor("Check file is gone: clippy.toml");
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/stale-dead-check-light.png`),
    );
  },
  SHOT_TIMEOUT,
);

test(
  "screenshot: proposed card from corrections",
  async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openRules("light");
    await app.waitFor("id:rules-tabs-proposed");
    await app.press("id:rules-tabs-proposed");
    await app.waitFor("From repeated review comments");
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/proposed-correction-light.png`),
    );
  },
  SHOT_TIMEOUT,
);
