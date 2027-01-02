import { open } from "nsh/test";

/** Opens a harness at the size used for screenshots and waits until `wait` shows. */
export async function openForShot(file: string, wait: string, colorScheme: "light" | "dark") {
  const app = await open(file, { platform: "macos", width: 1440, height: 900, colorScheme });
  await app.waitFor(wait);
  return app;
}
