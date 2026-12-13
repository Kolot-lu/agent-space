import { open } from "nsh/test";
import type { App } from "nsh/test";

export type HarnessSize = {
  readonly width?: number;
  readonly height?: number;
};

const HARNESS_DIR = "./tests";

/**
 * Headless desktop viewport used by most UI harness tests.
 */
export function openHarness(entry: string, size?: HarnessSize): Promise<App> {
  const file = entry.startsWith("./") ? entry : `${HARNESS_DIR}/${entry}`;
  return open(file, {
    platform: "macos",
    width: size?.width ?? 1100,
    height: size?.height ?? 720,
  });
}

export function screenTexts(app: App): string[] {
  return app.texts().map((item) => String(item));
}
