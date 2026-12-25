import { openChangesetReview } from "../changesets";
import { requestRulesTab } from "../rules";
import type { MessageNav } from "./message-target";

/** Workspace pages a message action can open. */
export type MessagePages = {
  readonly rules: () => void;
  readonly feed: () => void;
  readonly settings: (section: "secrets" | "repositories") => void;
};

/** Message "Open" targets: the review overlay, Rules (optionally on Proposed), Feed, settings pages. */
export function messageNav(pages: MessagePages): MessageNav {
  return {
    openChangeset: (id) => openChangesetReview(id),
    openRuleProposals: () => {
      requestRulesTab("proposed");
      pages.rules();
    },
    openRules: pages.rules,
    openFeed: pages.feed,
    openSettings: pages.settings,
  };
}
