/**
 * Devices shots. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const ENDPOINT = "k7q2m9x4t8w1z5c3v6b0n2d4f6g8h1jk";

type App = Awaited<ReturnType<typeof open>>;

async function launch(scheme: "light" | "dark", height = 900): Promise<App> {
  const app = await open("./harness-shot.tsx", {
    platform: "macos",
    width: 1440,
    height,
    colorScheme: scheme,
  });
  await app.waitFor("id:device-card-dev-build");
  return app;
}

async function addSheet(app: App, method: "p2p" | "ssh"): Promise<void> {
  await app.press("id:devices-add");
  await app.waitFor("id:add-device-methods");
  if (method === "ssh") {
    await app.press("id:add-device-method-ssh");
  }
}

test("screenshots of the Devices screen", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const shot = (name: string) => `${DIR}/devices-${name}-${scheme}.png`;
    const list = await launch(scheme);
    await list.screenshot(shot("list"));

    const p2p = await launch(scheme);
    await addSheet(p2p, "p2p");
    await p2p.screenshot(shot("add-1-method"));
    await p2p.press("id:add-device-next");
    await p2p.waitFor("id:add-device-endpoint");
    await p2p.type("id:add-device-endpoint", ENDPOINT);
    await p2p.type("id:add-device-code", "7K3QD-8M2XA");
    await p2p.screenshot(shot("add-2-p2p"));
    await p2p.press("id:add-device-next");
    await p2p.waitFor("id:add-device-done");
    await p2p.screenshot(shot("add-3-done"));

    const ssh = await launch(scheme);
    await addSheet(ssh, "ssh");
    await ssh.press("id:add-device-next");
    await ssh.waitFor("id:add-device-ssh-target");
    await ssh.type("id:add-device-ssh-target", "deploy@vps.example.invalid");
    await ssh.type("id:add-device-code", "7K3QD-8M2XA");
    await ssh.screenshot(shot("add-2-ssh"));

    const access = await launch(scheme, 1700);
    await access.press("id:pair-create");
    await access.waitFor("id:pairing-code-block");
    await access.screenshot(shot("this-device"));

    const remove = await launch(scheme);
    await remove.press("id:device-remove-dev-home");
    await remove.waitFor("id:remove-device-confirm");
    await remove.screenshot(shot("remove"));
  }
});
