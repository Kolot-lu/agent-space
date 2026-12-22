/**
 * Integrations shots. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

type Shot = {
  readonly entry: string;
  readonly name: string;
  readonly wait: string;
  readonly scheme: "light" | "dark";
  readonly size?: readonly [number, number];
};

const SHOTS: readonly Shot[] = [
  ...(["light", "dark"] as const).flatMap((scheme) => [
    { entry: "./harness-shot-not-connected.tsx", name: "not-connected", wait: "id:integrations-form-github", scheme },
    { entry: "./harness-shot.tsx", name: "connected", wait: "id:integrations-pr-38", scheme },
  ]),
  { entry: "./harness-shot-wrong-scopes.tsx", name: "wrong-scopes", wait: "id:integrations-scopes-github", scheme: "light" },
  { entry: "./harness-shot-not-connected.tsx", name: "not-connected-1100x700", wait: "id:integrations-form-github", scheme: "light", size: [1100, 700] },
];

test("screenshots of the Integrations screen", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const shot of SHOTS) {
    const [width, height] = shot.size ?? [1440, 900];
    const app = await open(shot.entry, {
      platform: "macos",
      width,
      height,
      colorScheme: shot.scheme,
    });
    await app.waitFor(shot.wait);
    const suffix = shot.size == null ? `-${shot.scheme}` : "-light";
    await app.screenshot(`${SCREENSHOT_DIR}/integrations-${shot.name}${suffix}.png`);
  }
});
