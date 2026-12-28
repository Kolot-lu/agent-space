import { expect, open, test } from "nsh/test";

test("a report card names its task before Tasks was opened, and the board is read once", async () => {
  const app = await open("./tests/test-feed-task-names.tsx", { width: 1200, height: 800 });
  await app.waitUntil(() => app.texts().map(String).includes("Report · Cart API"));
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:task-card-30000000-0000-4000-8000-000000000001");
  expect(app.texts().map(String)).toContain("board reads: 1");
});
