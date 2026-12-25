import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("the startup screen shows the product mark and name", async () => {
  const app = await open("./tests/test-app-starting.tsx", {
    platform: "macos",
    width: 800,
    height: 600,
  });
  await app.waitFor("id:app-starting-logo");
  expect(app.texts().join(" ")).toContain("Kolot Agent Space");
});

test("startup screen screenshots light and dark, dot mid-orbit", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-app-starting-mid-orbit.tsx", {
      platform: "macos",
      width: 800,
      height: 600,
      colorScheme: scheme,
    });
    await app.waitFor("id:app-starting-logo");
    await new Promise((resolve) => setTimeout(resolve, 300));
    try {
      await app.screenshot(`${SCREENSHOT_DIR}/app-starting-${scheme}.png`);
    } catch (error) {
      if (String(error).includes("real platform")) {
        return;
      }
      throw error;
    }
  }
});
