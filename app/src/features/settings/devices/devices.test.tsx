import { expect, open, test } from "nsh/test";
import { appTexts } from "../../questions/question-test-texts";

const ENDPOINT = "k7q2m9x4t8w1z5c3v6b0n2d4f6g8h1jk";

async function openScreen(entry: string) {
  const app = await open(entry, { platform: "macos", width: 1100, height: 900 });
  await app.waitFor("id:devices-screen");
  return app;
}

async function startAdd(
  app: Awaited<ReturnType<typeof openScreen>>,
  method: "ssh" | "vpn",
  field: string,
  value: string,
): Promise<void> {
  await app.waitFor("id:devices-add");
  await app.press("id:devices-add");
  await app.press(`id:add-device-method-${method}`);
  await app.press("id:add-device-next");
  await app.waitFor(`id:${field}`);
  await app.type(`id:${field}`, value);
  await app.type("id:add-device-code", "ABCDE-12345");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-done");
}

const hasText = (app: { texts: () => unknown[] }, part: string): boolean =>
  appTexts(app).some((text) => text.includes(part));

const logOf = (app: { texts: () => unknown[] }): string =>
  appTexts(app).filter((text) => text.includes("{")).join("\n");

test("every device state is on its card", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:device-card-dev-build");
  expect(hasText(app, "build-server")).toBe(true);
  expect(hasText(app, "38 ms")).toBe(true);
  expect(hasText(app, "Offline · 2 h ago")).toBe(true);
  expect(hasText(app, "connection timed out")).toBe(true);
  expect(hasText(app, "Incompatible")).toBe(true);
  expect(hasText(app, "0.0.9")).toBe(true);
  expect(hasText(app, "Unauthorized")).toBe(true);
  expect(hasText(app, "Access revoked or key changed. Pair again to reconnect.")).toBe(true);
  expect(hasText(app, "View only")).toBe(true);
  expect(hasText(app, "Full control")).toBe(true);
});

test("without devices the screen offers Add device", async () => {
  const app = await openScreen("./harness-empty.tsx");
  await app.waitFor("id:devices-empty");
  expect(hasText(app, "No remote devices yet")).toBe(true);
  expect(app.shows("id:devices-empty-add")).toBe(true);
});

test("rename is inline and sends rename_device", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:device-rename-dev-build");
  await app.press("id:device-rename-dev-build");
  await app.clear("id:device-rename-input-dev-build");
  await app.type("id:device-rename-input-dev-build", "ci-runner");
  await app.press("id:device-rename-save-dev-build");
  await app.waitUntil(() => hasText(app, "ci-runner"));
  expect(logOf(app)).toContain('"type":"rename_device"');
});

test("reconnect asks the sidecar and shows Connecting", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:device-reconnect-dev-home");
  await app.press("id:device-reconnect-dev-home");
  await app.waitUntil(() => hasText(app, "Connecting"));
  expect(logOf(app)).toContain('"type":"reconnect_device","device":"dev-home"');
});

test("remove revokes on the device by default", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:device-remove-dev-lab");
  await app.press("id:device-remove-dev-lab");
  await app.waitFor("id:remove-device-confirm");
  await app.press("id:remove-device-confirm");
  await app.waitUntil(() => !app.shows("id:device-card-dev-lab"));
  expect(logOf(app)).toContain('"type":"remove_device","device":"dev-lab","revoke_remote":true');
});

test("remove can keep the device's access", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:device-remove-dev-old");
  await app.press("id:device-remove-dev-old");
  await app.waitFor("id:remove-device-revoke");
  await app.press("id:remove-device-revoke");
  await app.press("id:remove-device-confirm");
  await app.waitUntil(() => !app.shows("id:device-card-dev-old"));
  expect(logOf(app)).toContain('"device":"dev-old","revoke_remote":false');
});

test("change connection sends set_transport", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:device-change-dev-lab");
  await app.press("id:device-change-dev-lab");
  await app.waitFor("id:change-connection-url");
  await app.clear("id:change-connection-url");
  await app.type("id:change-connection-url", "wss://10.0.0.5:7420");
  await app.press("id:change-connection-save");
  await app.waitUntil(() => hasText(app, "wss://10.0.0.5:7420"));
  expect(logOf(app)).toContain('"type":"set_transport"');
});

test("add device over P2P: method, connect, done with a new name", async () => {
  const app = await openScreen("./harness-empty.tsx");
  await app.waitFor("id:devices-add");
  await app.press("id:devices-add");
  await app.waitFor("id:add-device-methods");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-endpoint");
  await app.type("id:add-device-endpoint", ENDPOINT);
  await app.type("id:add-device-code", "abcde12345");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-done");
  expect(hasText(app, "changes:1")).toBe(true);
  expect(hasText(app, "Full control")).toBe(true);
  // Nothing typed yet: the device is named after its daemon.
  expect(app.value("id:add-device-name")).toBe("build-box");
  await app.clear("id:add-device-name");
  await app.type("id:add-device-name", "studio-pc");
  await app.press("id:add-device-next");
  await app.waitUntil(() => app.shows("id:devices-grid"));
  expect(hasText(app, "studio-pc")).toBe(true);
  expect(hasText(app, "changes:2")).toBe(true);
  const log = logOf(app);
  expect(log).toContain('"type":"add_device"');
  expect(log).toContain('"kind":"iroh"');
  expect(log).toContain('"type":"rename_device"');
  expect(log.includes("ABCDE")).toBe(false);
});

test("add device over SSH uses the remote port default", async () => {
  const app = await openScreen("./harness-view-only.tsx");
  await startAdd(app, "ssh", "add-device-ssh-target", "deploy@vps.example.invalid");
  expect(hasText(app, "View only")).toBe(true);
  expect(logOf(app)).toContain('"kind":"ssh","target":"deploy@vps.example.invalid","remote_port":7420');
});

test("add device over VPN sends a direct transport", async () => {
  const app = await openScreen("./harness-empty.tsx");
  await startAdd(app, "vpn", "add-device-url", "ws://10.0.0.2:7420");
  expect(logOf(app)).toContain('"kind":"direct","url":"ws://10.0.0.2:7420"');
});

test("an error from AddDevice is shown inline and the sheet stays on step 2", async () => {
  const app = await openScreen("./harness-add-error.tsx");
  await app.waitFor("id:devices-add");
  await app.press("id:devices-add");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-endpoint");
  await app.type("id:add-device-endpoint", ENDPOINT);
  await app.type("id:add-device-code", "ABCDE-12345");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-error");
  expect(hasText(app, "wrong or expired pairing code")).toBe(true);
  expect(app.shows("id:add-device-done")).toBe(false);
});

test("a malformed code is rejected before anything is sent", async () => {
  const app = await openScreen("./harness-empty.tsx");
  await app.waitFor("id:devices-add");
  await app.press("id:devices-add");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-endpoint");
  await app.type("id:add-device-endpoint", ENDPOINT);
  await app.type("id:add-device-code", "123");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-error");
  expect(logOf(app).includes("add_device")).toBe(false);
});

test("this device: a pairing code with a countdown, paired clients and the audit log", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:pair-create");
  await app.press("id:pair-create");
  await app.waitFor("id:pairing-code-block");
  expect(hasText(app, "7K3QD-8M2XA")).toBe(true);
  expect(hasText(app, "Expires in 9:41")).toBe(true);
  expect(logOf(app)).toContain('"type":"create_pairing_code","permission":"full"');
  expect(app.shows("id:paired-client-work-laptop")).toBe(true);
  expect(app.shows("id:paired-client-review-tablet")).toBe(true);
  expect(hasText(app, "work-laptop · StartAgent")).toBe(true);
  expect(hasText(app, "review-tablet · StopAgent")).toBe(true);
});

test("this device: revoking a paired client asks first", async () => {
  const app = await openScreen("./harness-list.tsx");
  await app.waitFor("id:paired-revoke-review-tablet");
  await app.press("id:paired-revoke-review-tablet");
  await app.waitFor("id:revoke-client-confirm");
  await app.press("id:revoke-client-confirm");
  await app.waitUntil(() => !app.shows("id:paired-client-review-tablet"));
  expect(logOf(app)).toContain('"type":"revoke_client"');
});

test("a pasted pair link fills the endpoint id field", async () => {
  const app = await openScreen("./harness-empty.tsx");
  await app.waitFor("id:devices-add");
  await app.press("id:devices-add");
  await app.press("id:add-device-next");
  await app.waitFor("id:add-device-link");
  await app.type("id:add-device-link", `kas://pair?code=ABCDE-12345&fp=AAAA&iroh=${ENDPOINT}`);
  await app.waitUntil(() => app.value("id:add-device-endpoint") === ENDPOINT);
});
