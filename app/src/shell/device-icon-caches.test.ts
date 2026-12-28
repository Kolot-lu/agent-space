import { expect, test } from "nsh/test";
import type { CommandOutput } from "../generated";
import { createDeviceIconCaches } from "./device-icon-caches";
import { createFakeDevice } from "./devices/fake-device";

const pause = () => new Promise((resolve) => setTimeout(resolve, 20));

async function daemon(answer: () => CommandOutput) {
  const fake = createFakeDevice({ answer });
  fake.client.start();
  await pause();
  fake.welcome();
  await pause();
  return fake;
}

test("an icon that failed is asked for again once its device reconnects", async () => {
  let ready = false;
  const fake = await daemon(() =>
    ready ? { type: "project_icon", mime: "image/png", data_base64: "AAAA" } : { type: "done" },
  );
  const icons = createDeviceIconCaches({ deviceOf: () => "vps", clientOf: () => fake.client });
  expect(await icons.view().getDataUrl("p")).toBe(null);
  ready = true;
  // the failure is kept, so a screen that redraws does not ask over and over
  expect(await icons.view().getDataUrl("p")).toBe(null);
  icons.reconnected("vps");
  expect(await icons.view().getDataUrl("p")).toBe("data:image/png;base64,AAAA");
  icons.reconnected("vps");
  await icons.view().getDataUrl("p");
  expect(fake.sent().filter((c) => c.type === "get_project_icon").length).toBe(2);
  fake.client.dispose();
});
