/**
 * Visual review shots. `KAS_SCREENSHOT_DIR=… nsh test providers-settings-screenshots.test.tsx --target macos`;
 * unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function shot(
  harness: string,
  scheme: "light" | "dark",
  name: string,
  prepare: (app: Awaited<ReturnType<typeof open>>) => Promise<void>,
): Promise<boolean> {
  const app = await open(harness, {
    platform: "macos",
    width: 1300,
    height: 900,
    colorScheme: scheme,
  });
  await prepare(app);
  try {
    await app.screenshot(`${DIR}/${name}-${scheme}.png`);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return false;
    }
    throw error;
  }
  return true;
}

test("screenshots of Settings providers and sign-in sheet", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const settings = "./tests/test-providers-settings.tsx";
    const ok = await shot(settings, scheme, "settings-providers", async (app) => {
      await app.waitFor("id:settings-provider-claude-update");
    });
    if (!ok) {
      return;
    }
    await shot(settings, scheme, "settings-providers-confirm", async (app) => {
      await app.waitFor("id:settings-provider-claude-remove");
      await app.press("id:settings-provider-claude-remove");
      await app.waitFor("id:settings-provider-claude-confirm");
    });
    await shot(settings, scheme, "settings-diagnostics", async (app) => {
      await app.press("id:app-settings-nav-diagnostics");
      await app.waitFor("id:doctor-table-header");
    });
    const newAgent = "./tests/test-new-agent.tsx";
    await shot(newAgent, scheme, "new-agent-blocked", async (app) => {
      await app.waitFor("id:workspace-agents-new");
      await app.press("id:workspace-agents-new");
      await app.type("id:new-agent-role", "backend");
      await app.waitFor("id:provider-blocked-banner");
    });
    await shot(newAgent, scheme, "new-agent-sign-in", async (app) => {
      await app.waitFor("id:workspace-agents-new");
      await app.press("id:workspace-agents-new");
      await app.type("id:new-agent-role", "backend");
      await app.waitFor("id:provider-blocked-setup");
      await app.press("id:provider-blocked-setup");
      await app.waitFor("id:provider-sign-in-dialog");
    });
  }
});
