import process from "process";
import { expect, open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const texts = (app: { texts: () => unknown[] }) => app.texts().map((t) => String(t)).join("\n");

test("a remote picked file uploads in chunks, shows its percent and cancels on remove", async () => {
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./composer-upload-shot.tsx", { platform: "macos", width: 700, height: 300, colorScheme: scheme });
    await app.waitFor("id:add");
    await new Promise((resolve) => setTimeout(resolve, 50));
    await app.press("id:add");
    await app.waitFor("Uploading 42 %");
    expect(texts(app).includes("cannot send")).toBe(true);
    expect(texts(app).includes("begin_upload,upload_chunk")).toBe(true);
    if (DIR !== "") {
      await app.screenshot(`${DIR}/composer-uploading-${scheme}.png`);
    }
    await app.press("id:composer-att-att-1-remove");
    await app.waitFor("begin_upload,upload_chunk,cancel_upload");
    expect(texts(app).includes("finish_upload")).toBe(false);
  }
});

test("a remote sent attachment can be downloaded and shows Saved", async () => {
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./sent-attachments-remote-shot.tsx", { platform: "macos", width: 700, height: 300, colorScheme: scheme });
    await app.waitFor("id:sent-download-att-1");
    await new Promise((resolve) => setTimeout(resolve, 50));
    if (DIR !== "") {
      await app.screenshot(`${DIR}/sent-control-${scheme}.png`);
    }
    await app.press("id:sent-download-att-1");
    await app.waitFor("Saved");
    expect(texts(app).includes("/Users/me/Downloads/report.pdf.part -> /Users/me/Downloads/report.pdf")).toBe(true);
    if (DIR !== "") {
      await app.screenshot(`${DIR}/sent-download-${scheme}.png`);
    }
  }
});

test("a sent attachment on this device has no download control", async () => {
  const app = await open("./sent-attachments-local-shot.tsx", { platform: "macos", width: 700, height: 300 });
  await app.waitFor("report.pdf · 5 B");
  expect(texts(app).includes("Download")).toBe(false);
  expect(app.shows("id:sent-download-att-1")).toBe(false);
});
