/**
 * The pictures of the README: the whole app on one sample project, light and dark.
 * Make them again, on a Mac, from `app/`:
 *
 *   KAS_SCREENSHOT_DIR=../.github/assets/readme nsh test readme-screenshots.test.tsx --target macos
 */
import process from "process";
import { open, test } from "nsh/test";
import { QUESTION, REVIEW_TASK } from "./tests/showcase-data";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

type App = Awaited<ReturnType<typeof open>>;

const shows = (app: App, part: string): boolean =>
  app.texts().map(String).some((text) => text.includes(part));

/** Each view: how to get there from the Feed, and what tells that it has loaded. */
const VIEWS: readonly { readonly name: string; readonly go: (app: App) => Promise<void> }[] = [
  {
    name: "feed",
    go: async (app) => {
      await app.waitUntil(() => shows(app, "Report · Checkout flow"));
      await app.waitUntil(() => shows(app, "The checkout flow is ready for review"));
      await app.waitFor(`id:needs-you-answer-${QUESTION.id}`);
    },
  },
  {
    name: "plan",
    go: async (app) => {
      await app.press("Plan");
      await app.waitFor("id:plan-now-phase");
    },
  },
  {
    name: "tasks",
    go: async (app) => {
      await app.press("Tasks");
      await app.press(`id:task-card-${REVIEW_TASK}`);
      await app.waitUntil(() => shows(app, "web/checkout/payment.tsx"));
    },
  },
  {
    name: "agents",
    go: async (app) => {
      await app.press("id:workspace-nav-agents");
      await app.waitFor("id:agents-page");
      await app.press("id:agents-page-choose-backend");
      await app.waitUntil(() => shows(app, "nextest"));
    },
  },
  {
    name: "question",
    go: async (app) => {
      await app.waitUntil(() => shows(app, "Report · Checkout flow"));
      await app.waitFor(`id:needs-you-answer-${QUESTION.id}`);
      await app.press(`id:needs-you-answer-${QUESTION.id}`);
      await app.waitFor("id:question-dialog");
    },
  },
];

for (const view of VIEWS) {
  for (const colorScheme of ["light", "dark"] as const) {
    test(`README picture: ${view.name}, ${colorScheme}`, async () => {
      if (DIR === "") {
        return;
      }
      const app = await open("./tests/test-showcase.tsx", {
        platform: "macos",
        width: 1440,
        height: 900,
        colorScheme,
      });
      await app.waitFor("id:feed-composer");
      await view.go(app);
      await app.screenshot(`${DIR}/${view.name}-${colorScheme}.png`);
    });
  }
}
