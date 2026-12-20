/**
 * Question UI review shots.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { appTexts } from "./question-test-texts";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of questions in feed, timeline and agent view", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const feedLight = await open("../workspace/feed/feed-shot-question.tsx", {
    platform: "macos",
    width: 1100,
    height: 1100,
    colorScheme: "light",
  });
  await feedLight.waitUntil(() =>
    appTexts(feedLight).some((text) =>
      text.includes("asks · escalated by coordinator"),
    ),
  );
  try {
    await feedLight.screenshot(`${SCREENSHOT_DIR}/feed-question-light.png`);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return;
    }
    throw error;
  }

  const feedDark = await open("../workspace/feed/feed-shot-question.tsx", {
    platform: "macos",
    width: 1100,
    height: 1100,
    colorScheme: "dark",
  });
  await feedDark.waitUntil(() =>
    appTexts(feedDark).some((text) =>
      text.includes("asks · escalated by coordinator"),
    ),
  );
  await feedDark.screenshot(`${SCREENSHOT_DIR}/feed-question-dark.png`);

  const timeline = await open("../tasks/timeline-question-shot.tsx", {
    platform: "macos",
    width: 900,
    height: 800,
    colorScheme: "light",
  });
  await timeline.waitFor("id:timeline-bar-0");
  await timeline.press("id:timeline-bar-0");
  await timeline.waitUntil(() =>
    appTexts(timeline).some((text) => text.includes("Answered from memory")),
  );
  await timeline.screenshot(`${SCREENSHOT_DIR}/timeline-question-memory.png`);
  await timeline.press("id:timeline-bar-1");
  await timeline.waitUntil(() =>
    appTexts(timeline).some((text) => text.includes("Waiting on you")),
  );
  await timeline.screenshot(`${SCREENSHOT_DIR}/timeline-question-waiting.png`);

  const both = await open("../tasks/timeline-question-both-shot.tsx", {
    platform: "macos",
    width: 900,
    height: 700,
    colorScheme: "light",
  });
  await both.waitUntil(() =>
    appTexts(both).some((text) => text.includes("Answered from memory")),
  );
  await both.screenshot(`${SCREENSHOT_DIR}/timeline-questions.png`);

  const agent = await open("../workspace/agent-question-shot.tsx", {
    platform: "macos",
    width: 900,
    height: 800,
    colorScheme: "light",
  });
  await agent.waitUntil(() =>
    appTexts(agent).some((text) => text.includes("Waiting on you")),
  );
  await agent.screenshot(`${SCREENSHOT_DIR}/agent-question-waiting.png`);
});
