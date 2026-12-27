import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("typed text shows while a long reply streams in, drawn less often than it arrives", async () => {
  const app = await openHarness("./tests/test-long-reply.tsx");
  const count = (name: string): number =>
    Number(screenTexts(app).find((t) => t.startsWith(`${name} `))?.slice(name.length + 1));
  await app.waitUntil(() => screenTexts(app).includes("Message 2000"));
  await app.press("id:harness-stream");
  await app.waitUntil(() => count("sent") > 5);
  await app.type("id:feed-composer", "typed meanwhile");
  expect(app.value("id:feed-composer")).toBe("typed meanwhile");
  expect(count("sent")).toBeLessThan(500);
  await app.waitUntil(() => screenTexts(app).includes("reply whole"), { timeout: 30_000 });
  // The store holds the whole reply first; the feed draws it on its next frame.
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("piece500;")), {
    timeout: 5_000,
  });
  expect(count("draws")).toBeGreaterThan(1);
  expect(count("draws")).toBeLessThan(250);
}, 60_000);
