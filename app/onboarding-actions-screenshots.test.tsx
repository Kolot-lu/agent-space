/**
 * Review shots: onboarding last run + summary, Rules bulk actions, actionable messages with
 * sidebar badges, and the repository access dropdown — light and dark.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SCHEMES = ["light", "dark"] as const;
type Scheme = (typeof SCHEMES)[number];

function openAt(file: string, scheme: Scheme, width = 1440, height = 900) {
  return open(file, { platform: "macos", width, height, colorScheme: scheme });
}

async function shot(app: { screenshot: (path: string) => Promise<unknown> }, name: string): Promise<boolean> {
  try {
    await app.screenshot(`${DIR}/${name}.png`);
    return true;
  } catch (error) {
    if (String(error).includes("real platform")) {
      return false;
    }
    throw error;
  }
}

test("screenshots of onboarding, rules bulk actions, message actions and repo access", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of SCHEMES) {
    const onboard = await openAt("./src/features/changesets/changeset-harness-onboard-last.tsx", scheme, 1100, 1500);
    await onboard.waitFor("id:changeset-item-3-icon-preview");
    if (!(await shot(onboard, `onboarding-last-run-${scheme}`))) {
      return;
    }

    const rules = await openAt("./tests/test-rules.tsx", scheme);
    await rules.waitFor("id:rules-tabs-proposed");
    await rules.press("id:rules-tabs-proposed");
    await rules.waitFor("id:rules-triage-open");
    await rules.press("id:rules-triage-open");
    await rules.waitFor("id:rules-triage-send");
    await shot(rules, `rules-proposed-triage-${scheme}`);
    await rules.press("id:rules-approve-all");
    await rules.waitFor("id:rules-approve-all-confirm-yes");
    await shot(rules, `rules-approve-all-confirm-${scheme}`);

    const messages = await openAt("./tests/test-message-actions.tsx", scheme, 1200, 900);
    await messages.waitFor("id:workspace-nav-rules-count");
    await messages.press("id:workspace-nav-messages");
    await messages.waitFor("id:message-row-22222222-2222-4222-8222-000000000001-actions-approve");
    await messages.waitFor("id:message-row-22222222-2222-4222-8222-000000000003-actions-approve");
    await shot(messages, `messages-actions-badges-${scheme}`);

    const repos = await openAt("./src/features/repositories/shop-harness-repositories.tsx", scheme);
    await repos.waitFor("id:repositories-cell-backend-backend");
    await repos.press("id:repositories-cell-backend-backend");
    await repos.waitFor("id:repositories-cell-backend-backend-option-read");
    await shot(repos, `repositories-access-dropdown-${scheme}`);
  }
});
