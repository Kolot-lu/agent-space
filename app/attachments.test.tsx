import { expect, open, test } from "nsh/test";

test("pick uploads each file and shows composer chips", async () => {
  const app = await open("./tests/test-attachments-composer.tsx", {
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-send-input-attach");
  await app.press("id:workspace-send-input-attach");
  await app.waitFor("text:checkout-422.png");
  expect(app.shows("text:error.log")).toBe(true);
});

test("paste screenshot uploads bytes with the screenshot name pattern", async () => {
  const app = await open("./tests/test-attachments-composer.tsx", {
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:harness-paste-image");
  await app.press("id:harness-paste-image");
  await app.waitFor("text:/Screenshot \\d{2}-\\d{2}-\\d{2}\\.png/");
});

test("remove chip drops the pending attachment", async () => {
  const app = await open("./tests/test-attachments-composer.tsx", {
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-send-input-attach");
  await app.press("id:workspace-send-input-attach");
  await app.waitFor("text:checkout-422.png");
  await app.press("label:Remove checkout-422.png");
  await app.waitFor("text:checkout-422.png", { state: "gone" });
});

test("send works with only attachments and empty text", async () => {
  const app = await open("./tests/test-attachments-composer.tsx", {
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-send-input-attach");
  await app.press("id:workspace-send-input-attach");
  await app.waitFor("text:checkout-422.png");
  await app.press("id:workspace-send");
  await app.waitUntil(() =>
    app.texts().some((text) => String(text).includes("|")),
  );
  const sent = app.texts().map(String).find((text) => text.includes("|"));
  expect(sent ?? "").toMatch(/^\|/);
});

test("upload error shows the daemon message on the chip", async () => {
  const app = await open("./tests/test-attachments-error.tsx", {
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:workspace-send-input-attach");
  await app.press("id:workspace-send-input-attach");
  await app.waitFor("text:File is too large (21 MB). The limit is 20 MB.");
});

test("sent user row shows a thumbnail and a file chip", async () => {
  const app = await open("./tests/test-attachments-sent.tsx", {
    width: 1100,
    height: 720,
  });
  await app.waitFor("label:Open image checkout-422.png");
  expect(app.shows("text:error.log · 14 KB")).toBe(true);
});

test("lightbox opens from a thumbnail and closes with Escape", async () => {
  const app = await open("./tests/test-attachments-lightbox.tsx", {
    width: 1100,
    height: 720,
  });
  await app.waitFor("label:Open image checkout-422.png");
  await app.press("label:Open image checkout-422.png");
  await app.waitFor("id:activity-lightbox");
  expect(app.shows("text:/checkout-422\\.png · 240 KB · You ·/")).toBe(true);
  await app.keyboard.press("escape");
  await app.waitFor("id:activity-lightbox", { state: "gone" });
});
