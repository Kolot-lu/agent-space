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

const pause = () => new Promise((resolve) => setTimeout(resolve, 300));

/** The worker's own page, settled. */
async function openWorker() {
  const app = await openHarness("./tests/test-project-resave.tsx", { width: 1400, height: 800 });
  const line = (start: string) => screenTexts(app).find((t) => t.startsWith(start)) ?? "";
  const worker = SAMPLE_AGENTS.find((a) => a.kind !== "coordinator")!;
  await app.waitUntil(() => line("timeline reads ") === "timeline reads 1");
  await app.press(`id:workspace-agent-${worker.id}`);
  await app.waitFor("id:workspace-detail");
  await pause();
  return { app, line };
}

test("saving an agent keeps the timeline on its own page", async () => {
  const { app, line } = await openWorker();
  const before = line("timeline reads ");
  await app.press("id:harness-resave-agent");
  await app.press("id:harness-resave-agent");
  await pause();
  expect(line("timeline reads ")).toBe(before);
});

test("saving an agent reads its questions, queue, models and preview no more often", async () => {
  const { app, line } = await openWorker();
  await app.press("Preview");
  await pause();
  const before = line("agent reads ");
  expect(before).not.toContain("=0");
  await app.press("id:harness-resave-agent");
  await app.press("id:harness-resave-agent");
  await pause();
  expect(line("agent reads ")).toBe(before);
});

test("after the client is replaced the timeline listens to the new one", async () => {
  const { app, line } = await openWorker();
  const before = line("timeline reads ");
  await app.press("id:harness-replace-client");
  await pause();
  expect(line("timeline reads ")).not.toBe(before);
  await app.press("id:harness-push-event");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("from client 2")));
});
