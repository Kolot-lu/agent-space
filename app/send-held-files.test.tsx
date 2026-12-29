import { expect, test } from "nsh/test";
import { openHarness } from "./harness";

const CHIP = "id:workspace-send-input-att-att-1";

test("attached files leave with the message and come back when it fails", async () => {
  const app = await openHarness("./tests/test-send-held-files.tsx");
  await app.waitFor("id:workspace-send-input");
  await app.press("id:files-add");
  await app.waitUntil(() => app.accessibility("id:workspace-send")?.disabled !== true);
  await app.press("id:workspace-send");
  await app.waitFor(CHIP, { state: "gone" });
  await app.press("id:files-fail");
  await app.waitFor(CHIP);
  await app.press("id:workspace-send");
  await app.press("id:files-ok");
  await app.waitFor(CHIP, { state: "gone" });
  expect(app.accessibility("id:workspace-send")?.disabled).toBe(true);
});
