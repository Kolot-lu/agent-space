import { expect, open, test } from "nsh/test";

async function launch(entry: string) {
  const app = await open(entry, { platform: "macos", width: 1280, height: 860 });
  await app.waitFor("id:commands-device-name");
  return app;
}

/** The device named over the load gauges: the text after the screen's intro. */
function commandsDevice(app: Awaited<ReturnType<typeof launch>>): string | undefined {
  const texts = app.texts().map(String);
  return texts[texts.findIndex((t) => t.startsWith("Tests, end-to-end runs")) + 1];
}

const ICONS = "icons data:image/local;base64,AAAA data:image/remote;base64,AAAA";

test("Commands names the other device, and each project's icon comes from its own device", async () => {
  const app = await launch("./tests/test-remote-shell-remote.tsx");
  await app.waitUntil(() => app.texts().map(String).includes("vps-hetzner"));
  expect(commandsDevice(app)).toBe("vps-hetzner");
  await app.waitUntil(() => app.texts().map(String).includes(ICONS));
});

test("Commands calls this device This computer", async () => {
  const app = await launch("./tests/test-remote-shell-local.tsx");
  expect(commandsDevice(app)).toBe("This computer");
});
