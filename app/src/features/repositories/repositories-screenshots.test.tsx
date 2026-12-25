/**
 * Repositories and Secrets shots. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of repositories and secrets", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const repos = await open("./shop-harness-repositories.tsx", {
      platform: "macos",
      width: 1440,
      height: 900,
      colorScheme: scheme,
    });
    await repos.waitFor("id:repositories-row-backend");
    await repos.waitFor("id:repositories-checks-backend");
    await repos.screenshot(`${SCREENSHOT_DIR}/repositories-${scheme}.png`);

    const longBranch = await open("./shop-harness-repositories-long-branch.tsx", {
      platform: "macos",
      width: 1280,
      height: 800,
      colorScheme: scheme,
    });
    await longBranch.waitFor("id:repositories-row-frontend");
    await longBranch.waitFor("id:repositories-status-frontend");
    await longBranch.screenshot(`${SCREENSHOT_DIR}/repositories-long-branch-${scheme}.png`);

    const secrets = await open("../secrets/shop-harness-secrets.tsx", {
      platform: "macos",
      width: 1440,
      height: 900,
      colorScheme: scheme,
    });
    await secrets.waitFor("id:secrets-row-DATABASE_URL");
    await secrets.press("id:secrets-reveal-DATABASE_URL");
    await secrets.waitFor("id:secrets-value-DATABASE_URL");
    await secrets.screenshot(`${SCREENSHOT_DIR}/secrets-${scheme}.png`);
  }

  const importShot = await open("../secrets/shop-harness-secrets.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await importShot.waitFor("id:secrets-import-open");
  await importShot.press("id:secrets-import-open");
  await importShot.waitFor("id:secrets-import");
  await importShot.screenshot(`${SCREENSHOT_DIR}/secrets-import.png`);

  const audit = await open("../secrets/shop-harness-secrets.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await audit.waitFor("id:secrets-tabs");
  await audit.press("text:Audit 3");
  await audit.waitFor("id:secrets-audit");
  await audit.screenshot(`${SCREENSHOT_DIR}/secrets-audit.png`);

  const grant = await open("../secrets/shop-harness-secrets.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await grant.waitFor("id:secrets-request-STRIPE_KEY");
  await grant.screenshot(`${SCREENSHOT_DIR}/secrets-permission.png`);
});
