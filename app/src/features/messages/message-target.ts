import { signal } from "nsh";
import {
  approveChange,
  approveRule,
  errorMessage,
  getChangeset,
  getRule,
  rejectChange,
  rejectRule,
  type DaemonClient,
} from "../../api";
import type { ChangesetDto, MessageTargetDto, ProjectId, RuleView } from "../../generated";

/** Where "Open" takes the user; the workspace maps these to its pages. */
export type MessageNav = {
  readonly openChangeset: (id: string) => void;
  readonly openRuleProposals: () => void;
  readonly openRules: () => void;
  readonly openFeed: () => void;
  readonly openSettings: (section: "secrets" | "repositories") => void;
};

/** What a targeted message offers right now. */
export type MessageActionState =
  | { readonly kind: "loading" }
  | { readonly kind: "decide"; readonly note: string }
  | { readonly kind: "open"; readonly label: string; readonly note: string }
  | { readonly kind: "error"; readonly text: string };

/** Open label and note for targets that never offer Approve/Reject. */
export function staticAction(target: MessageTargetDto): MessageActionState | null {
  switch (target.type) {
    case "rule_proposals":
      return { kind: "open", label: "Open proposed rules", note: "" };
    case "question":
      return { kind: "open", label: "Open in Feed", note: "Questions are answered in the Feed" };
    case "page":
      return target.page === "secrets"
        ? { kind: "open", label: "Open Secrets", note: "" }
        : { kind: "open", label: "Open Repositories", note: "" };
    case "changeset":
    case "rule":
      return null;
  }
}

/** One pending item → Approve/Reject; several → Open review; none → Open with a note. */
export function changesetAction(sheet: ChangesetDto): MessageActionState {
  const pending = sheet.items.filter((item) => item.status === "pending");
  if (pending.length === 1) {
    return { kind: "decide", note: "1 change needs approval" };
  }
  const note = pending.length === 0 ? "Nothing waits for approval" : `${pending.length} changes need approval`;
  return { kind: "open", label: "Open review", note };
}

/** A proposed rule → Approve/Reject; any other status → Open Rules with the status. */
export function ruleAction(rule: RuleView): MessageActionState {
  if (rule.status === "proposed") {
    return { kind: "decide", note: "Rule proposal" };
  }
  return { kind: "open", label: "Open Rules", note: `Rule is ${rule.status}` };
}

/** Runs "Open" for a target. */
export function openTarget(target: MessageTargetDto, nav: MessageNav): void {
  switch (target.type) {
    case "changeset":
      nav.openChangeset(target.id);
      return;
    case "rule":
      nav.openRules();
      return;
    case "rule_proposals":
      nav.openRuleProposals();
      return;
    case "question":
      nav.openFeed();
      return;
    case "page":
      nav.openSettings(target.page);
  }
}

/** Loads the live state of a message target and runs Approve/Reject on it. */
export function createMessageTarget(options: {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly target: MessageTargetDto;
}) {
  const { client, project, target } = options;
  const state = signal<MessageActionState>(staticAction(target) ?? { kind: "loading" });
  const acting = signal(false);
  let pendingIndex: number | null = null;

  async function load(): Promise<void> {
    if (staticAction(target) != null) {
      return;
    }
    try {
      if (target.type === "changeset") {
        const sheet = await getChangeset(client, project, target.id);
        pendingIndex = sheet.items.find((item) => item.status === "pending")?.index ?? null;
        state.set(changesetAction(sheet));
      } else if (target.type === "rule") {
        state.set(ruleAction((await getRule(client, project, target.id)).rule));
      }
    } catch (err) {
      state.set({ kind: "error", text: errorMessage(err) });
    }
  }

  async function decide(approve: boolean): Promise<void> {
    acting.set(true);
    try {
      if (target.type === "changeset" && pendingIndex != null) {
        const run = approve ? approveChange : rejectChange;
        await run(client, project, target.id, pendingIndex);
      } else if (target.type === "rule") {
        const args = { projectId: project, ruleId: target.id };
        await (approve ? approveRule(client, args) : rejectRule(client, args));
      }
      await load();
    } catch (err) {
      state.set({ kind: "error", text: errorMessage(err) });
    } finally {
      acting.set(false);
    }
  }

  return { state, acting, load, decide };
}
