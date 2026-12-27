import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import { SAMPLE_AGENTS } from "./src/features/workspace/sample-agents";

test("saving the project keeps the feed and the agents instead of reading them again", async () => {
  const app = await openHarness("./tests/test-project-resave.tsx");
  const reads = () => screenTexts(app).find((t) => t.startsWith("reads "));
  await app.waitUntil(() => screenTexts(app).includes("timeline reads 1"));
  await new Promise((resolve) => setTimeout(resolve, 300));
  const before = reads();
  await app.press("id:harness-resave");
  await app.press("id:harness-resave");
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(screenTexts(app).some((t) => t.includes("!!"))).toBe(true);
  expect(reads()).toBe(before);
});

test("saving the coordinator keeps its timeline instead of loading it again", async () => {
  const app = await openHarness("./tests/test-project-resave.tsx");
  const reads = () => screenTexts(app).find((t) => t.startsWith("timeline reads "));
  await app.waitUntil(() => screenTexts(app).includes("timeline reads 1"));
  await new Promise((resolve) => setTimeout(resolve, 300));
  const before = reads();
  await app.press("id:harness-resave-agent");
  await app.press("id:harness-resave-agent");
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(reads()).toBe(before);
});

test("saving an agent keeps the timeline on its own page", async () => {
  const app = await openHarness("./tests/test-project-resave.tsx");
  const reads = () => screenTexts(app).find((t) => t.startsWith("timeline reads "));
  const worker = SAMPLE_AGENTS.find((a) => a.kind !== "coordinator")!;
  await app.waitUntil(() => reads() === "timeline reads 1");
  await app.press(`id:workspace-agent-${worker.id}`);
  await app.waitFor("id:workspace-detail");
  await new Promise((resolve) => setTimeout(resolve, 300));
  const before = reads();
  await app.press("id:harness-resave-agent");
  await app.press("id:harness-resave-agent");
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(reads()).toBe(before);
});
