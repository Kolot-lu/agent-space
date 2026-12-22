/**
 * Templates shots. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of Settings → Templates", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const shot = async (name: string, steps: (app: Awaited<ReturnType<typeof open>>) => Promise<void>) => {
      const app = await open("./harness-main.tsx", {
        platform: "macos",
        width: 1280,
        height: 900,
        colorScheme: scheme,
      });
      await app.waitFor("id:template-card-starter-rust");
      await app.waitFor("RULES · 7");
      await steps(app);
      await app.screenshot(`${DIR}/templates-${name}-${scheme}.png`);
    };
    await shot("gallery", async () => undefined);
    await shot("detail-imported", async (app) => {
      await app.press("id:template-card-imported-standards");
      await app.waitFor("id:template-remove");
    });
    await shot("apply", async (app) => {
      await app.press("id:template-apply");
      await app.waitFor("id:apply-changes");
    });
    await shot("export", async (app) => {
      await app.press("id:templates-export");
      await app.waitFor("id:template-export-save");
    });
    await shot("import-git", async (app) => {
      await app.press("id:templates-import-git");
      await app.waitFor("id:template-import-url");
    });
  }
});
