import { expect, open, test } from "nsh/test";
import { appTexts } from "../features/questions/question-test-texts";

async function texts(app: Awaited<ReturnType<typeof openHarness>>) {
  await new Promise((resolve) => setTimeout(resolve, 50));
  return appTexts(app).join("\n");
}

async function openHarness() {
  const app = await open("./load-when-harness.tsx", {
    platform: "macos",
    width: 400,
    height: 300,
  });
  await app.waitFor("id:loads");
  return app;
}

test("loadWhen loads on mount, on a new source and not while the source is empty", async () => {
  const app = await openHarness();
  expect(await texts(app)).toContain("loads:a");
  await app.press("id:set-b");
  expect(await texts(app)).toContain("loads:a,b");
  await app.press("id:set-none");
  expect(await texts(app)).toContain("loads:a,b");
  await app.press("id:set-a");
  expect(await texts(app)).toContain("loads:a,b,a");
  expect(await texts(app)).toContain("loading:false");
});
