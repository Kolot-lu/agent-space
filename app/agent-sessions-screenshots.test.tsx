/**
 * Visual review shots for asleep / queued agents, the sessions chip and the session policy card.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

type App = Awaited<ReturnType<typeof open>>;

type Shot = {
  readonly file: string;
  readonly wait: string;
  readonly name: string;
  readonly height?: number;
  readonly after?: (app: App) => Promise<void>;
};

const SHOTS: readonly Shot[] = [
  { file: "./tests/test-sessions-asleep.tsx", wait: "id:activity-session-9", name: "asleep" },
  { file: "./tests/test-sessions-queued.tsx", wait: "id:workspace-session-action", name: "queued" },
  {
    file: "./tests/test-sessions-kept-awake.tsx",
    wait: "id:workspace-detail-kept-awake",
    name: "kept-awake",
  },
  {
    file: "./tests/test-sessions-limit-asleep.tsx",
    wait: "id:workspace-detail-limit-asleep",
    name: "limit-asleep",
  },
  {
    file: "./tests/test-sessions-kept-awake.tsx",
    wait: "id:sessions-chip",
    name: "slots-popover",
    after: async (app) => {
      await app.press("id:sessions-chip");
      await app.waitFor("id:sessions-chip-popover");
    },
  },
  {
    file: "./tests/test-resources-personal.tsx",
    wait: "id:session-policy-cap-seg",
    name: "policy-auto",
    height: 1500,
  },
  {
    file: "./tests/test-resources-manual.tsx",
    wait: "id:session-policy-cap-stepper",
    name: "policy-manual",
    height: 1500,
  },
];

async function takeOrSkip(shot: () => Promise<unknown>): Promise<"taken" | "skipped"> {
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

test("screenshots of agent session states light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const shot of SHOTS) {
    for (const scheme of ["light", "dark"] as const) {
      const app = await open(shot.file, {
        platform: "macos",
        width: 1280,
        height: shot.height ?? 800,
        colorScheme: scheme,
      });
      await app.waitFor(shot.wait);
      if (shot.after != null) {
        await shot.after(app);
      }
      const result = await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/sessions-${shot.name}-${scheme}.png`),
      );
      if (result === "skipped") {
        return;
      }
    }
  }
});
