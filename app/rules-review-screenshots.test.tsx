/**
 * Review shots: Rules → Proposed with Approve all / Reject all and the rejected list, the
 * Reject all confirm, and Messages with a rule-proposal row that has actions — light and dark.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { RULE_IDS } from "./tests/rules-sample";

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

test("screenshots of rule bulk actions, restore and rule-proposal messages", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of SCHEMES) {
    const rules = await openAt("./tests/test-rules.tsx", scheme);
    await rules.waitFor("id:rules-tabs-proposed");
    await rules.press("id:rules-tabs-proposed");
    await rules.waitFor("id:rules-reject-all");
    await rules.press("id:rules-retired-toggle");
    await rules.waitFor(`id:rules-restore-${RULE_IDS.retiredHook}`);
    if (!(await shot(rules, `rules-proposed-bulk-${scheme}`))) {
      return;
    }
    await rules.press("id:rules-reject-all");
    await rules.waitFor("id:rules-reject-all-confirm-yes");
    await shot(rules, `rules-reject-all-confirm-${scheme}`);

    const messages = await openAt("./tests/test-message-actions.tsx", scheme, 1200, 900);
    await messages.waitFor("id:workspace-nav-rules-count");
    await messages.press("id:workspace-nav-messages");
    await messages.waitFor("id:message-row-22222222-2222-4222-8222-000000000003-actions-approve");
    await shot(messages, `messages-rule-proposal-actions-${scheme}`);
  }
});
