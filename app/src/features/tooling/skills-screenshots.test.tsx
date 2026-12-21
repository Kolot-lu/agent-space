/**
 * Skills settings shots. Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";
import { SKILL_GIT_URL } from "./skills-fixtures";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of skills in project settings", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await open("./skills-harness-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await light.waitFor("id:skills-row-rust-conventions");
  await light.waitFor("id:skills-request-cccccccc-cccc-4ccc-8ccc-cccccccccc97");
  await light.screenshot(`${SCREENSHOT_DIR}/skills-light.png`);

  const dark = await open("./skills-harness-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "dark",
  });
  await dark.waitFor("id:skills-row-rust-conventions");
  await dark.screenshot(`${SCREENSHOT_DIR}/skills-dark.png`);

  const git = await open("./skills-harness-git.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await git.waitFor("id:skills-from-git");
  await git.press("id:skills-from-git");
  await git.waitFor("id:skills-name");
  await git.type("id:skills-name", "planning");
  await git.type("id:skills-git-url", SKILL_GIT_URL);
  await git.press("id:skills-add-submit");
  await git.waitFor("id:skills-add-error");
  await git.screenshot(`${SCREENSHOT_DIR}/skills-git-error-light.png`);

  const empty = await open("./skills-harness-empty.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await empty.waitFor("id:skills-empty");
  await empty.screenshot(`${SCREENSHOT_DIR}/skills-empty-light.png`);
});
