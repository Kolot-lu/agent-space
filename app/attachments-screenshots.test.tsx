/**
 * Visual review shots for chat attachments.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function takeOrSkip(
  shot: () => Promise<unknown>,
): Promise<"taken" | "skipped"> {
  try {
    await shot();
    return "taken";
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return "skipped";
    }
    throw error;
  }
}

async function shotView(
  file: string,
  wait: string,
  name: string,
  size: { width: number; height: number },
  scheme: "light" | "dark",
  prepare?: (app: Awaited<ReturnType<typeof open>>) => Promise<void>,
): Promise<"taken" | "skipped"> {
  const app = await open(file, {
    platform: "macos",
    width: size.width,
    height: size.height,
    colorScheme: scheme,
  });
  await app.waitFor("id:attachments-root");
  if (prepare != null) {
    await prepare(app);
  }
  await app.waitFor(wait);
  return takeOrSkip(() =>
    app.screenshot(`${SCREENSHOT_DIR}/${name}-${size.width}-${scheme}.png`),
  );
}

test("screenshots of attachment composer, drop, sent, and lightbox", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const views: {
    file: string;
    wait: string;
    name: string;
    prepare?: (app: Awaited<ReturnType<typeof open>>) => Promise<void>;
  }[] = [
    {
      file: "./tests/test-attachments-composer-shot.tsx",
      wait: "text:error.log",
      name: "composer-chips",
      prepare: async (app) => {
        await app.waitFor("id:workspace-send-input-attach");
        await app.press("id:workspace-send-input-attach");
      },
    },
    {
      file: "./tests/test-attachments-error-shot.tsx",
      wait: "text:File is too large (21 MB). The limit is 20 MB.",
      name: "composer-error",
      prepare: async (app) => {
        await app.waitFor("id:workspace-send-input-attach");
        await app.press("id:workspace-send-input-attach");
      },
    },
    {
      file: "./tests/test-attachments-sent-shot.tsx",
      wait: "text:error.log · 14 KB",
      name: "sent-thumbs",
      prepare: async (app) => {
        await app.waitFor("label:Open image checkout-422.png");
      },
    },
    {
      file: "./tests/test-attachments-lightbox-shot.tsx",
      wait: "id:activity-lightbox",
      name: "lightbox",
      prepare: async (app) => {
        await app.waitFor("label:Open image checkout-422.png");
        await app.press("label:Open image checkout-422.png");
        await app.waitFor("id:activity-lightbox-image");
      },
    },
    {
      file: "./tests/test-attachments-drop-shot.tsx",
      wait: "id:chat-drop-overlay",
      name: "drop-overlay",
    },
  ];

  for (const view of views) {
    for (const scheme of ["light", "dark"] as const) {
      const result = await shotView(
        view.file,
        view.wait,
        view.name,
        { width: 1440, height: 900 },
        scheme,
        view.prepare,
      );
      if (result === "skipped") {
        return;
      }
    }
    const compact = await shotView(
      view.file,
      view.wait,
      view.name,
      { width: 1100, height: 700 },
      "light",
      view.prepare,
    );
    if (compact === "skipped") {
      return;
    }
  }
}, 180_000);
