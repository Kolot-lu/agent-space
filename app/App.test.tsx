import { expect, open, test } from "nsh/test";

test("shows chrome with connection status", async () => {
  const app = await open("./test-chrome.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  expect(app.texts()).toContain("Kolot Agent Space");
  expect(app.texts().some((t) => String(t).includes("status:"))).toBe(true);
});
