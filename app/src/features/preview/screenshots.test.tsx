/**
 * Preview column shots. Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

type Scheme = "light" | "dark";

const WINDOW = { width: 1440, height: 900 } as const;

/** Opens a harness in `scheme` and waits for its first meaningful view. */
const launch = (entry: string, scheme: Scheme, ready: string) =>
  open(entry, { ...WINDOW, platform: "macos", colorScheme: scheme }).then(
    async (app) => (await app.waitFor(ready), app),
  );

test("screenshots of the Preview column", async () => {
  const schemes: readonly Scheme[] = ["light", "dark"];
  for (const scheme of DIR === "" ? [] : schemes) {
    const shot = (name: string) => `${DIR}/preview-${name}-${scheme}.png`;

    const three = await launch("./harness-three.tsx", scheme, "id:preview-shot-s3");
    await three.screenshot(shot("servers"));

    const empty = await launch("./harness-empty.tsx", scheme, "id:preview-empty");
    await empty.screenshot(shot("empty"));

    const failed = await launch("./harness-capture-error.tsx", scheme, "id:preview-server-5173-shot");
    await failed.press("id:preview-server-5173-shot");
    await failed.waitFor("id:preview-server-5173-error");
    await failed.screenshot(shot("capture-error"));

    const forwarded = await launch("./harness-remote-forwarded.tsx", scheme, "id:preview-server-5173-stop-forward");
    await forwarded.screenshot(shot("remote-forwarded"));

    const opening = await launch("./harness-remote-opening.tsx", scheme, "id:preview-server-5173-stop-forward");
    await opening.screenshot(shot("remote-forwarding"));

    const refused = await launch("./harness-remote-error.tsx", scheme, "id:preview-server-5173-forward");
    await refused.press("id:preview-server-5173-forward");
    await refused.waitFor("id:preview-server-5173-forward-error");
    await refused.screenshot(shot("remote-error"));

    const viewOnly = await launch("./harness-remote-view-only.tsx", scheme, "id:preview-server-5173-forward");
    await viewOnly.screenshot(shot("remote-view-only"));

    const details = await launch("./harness-details.tsx", scheme, "id:agent-details");
    await details.screenshot(shot("details"));

    const settings = await open("../settings/preview/harness-settings.tsx", {
      ...WINDOW,
      height: 400,
      platform: "macos",
      colorScheme: scheme,
    });
    await settings.waitFor("id:preview-browser-current");
    await settings.screenshot(shot("settings"));
  }
});
