import { open } from "nsh/test";

/** Everything a screen shows, as strings. */
export function texts(app: { texts: () => unknown[] }): string[] {
  return app.texts().map((item) => String(item));
}

/** Opens a Feed harness window and waits until `shown` is on screen. */
export async function openFeedHarness(entry: string, shown: string) {
  const app = await open(entry, { platform: "macos", width: 1100, height: 1000 });
  await app.waitUntil(() => texts(app).some((text) => text.includes(shown)));
  return app;
}
