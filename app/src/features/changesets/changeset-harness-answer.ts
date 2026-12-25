import type { ChangesetDto, Command, CommandOutput } from "../../generated";
import type { FakeReply } from "./changeset-fake-client";
import { answerHistory, isHistoryMode } from "./changeset-harness-history";
import {
  ONBOARD_CHANGESET_ID,
  ONBOARD_RAN_AT_MS,
  onboardItems,
  reviewChangeset,
  sampleFindings,
} from "./changeset-fixtures";

type SheetBox = {
  (): ChangesetDto;
  set: (value: ChangesetDto) => void;
};

export type { SheetBox };

/** Fake-daemon replies for review, onboarding, badge and history harness modes. */
export function answerHarness(
  command: Command,
  last: {
    set: (value: string) => void;
  },
  log: { value: string },
  sheet: SheetBox,
  pending: { (): ChangesetDto[] },
  history: {
    (): ChangesetDto[];
    set: (value: ChangesetDto[]) => void;
  },
  mode: string,
): FakeReply {
  const encoded = JSON.stringify(command);
  log.value =
    isHistoryMode(mode) && log.value !== ""
      ? `${log.value}\n${encoded}`
      : encoded;
  // Commands are often sent from an effect; show them after that run, not inside it.
  const shown = log.value;
  queueMicrotask(() => last.set(shown));
  if (isHistoryMode(mode)) {
    return answerHistory(command, history);
  }
  if (command.type === "get_changeset") {
    const id =
      command.id === ONBOARD_CHANGESET_ID ? ONBOARD_CHANGESET_ID : sheet().id;
    return {
      ok: {
        type: "changeset",
        changeset:
          command.id === ONBOARD_CHANGESET_ID
            ? reviewChangeset({ id, items: onboardItems() })
            : sheet(),
      },
    };
  }
  if (command.type === "list_changesets") {
    const rows =
      mode === "badge" || mode === "badge-empty" || mode === "topbar"
        ? pending()
        : [];
    return { ok: { type: "changesets", changesets: rows } };
  }
  if (command.type === "approve_change") {
    const next = {
      ...markPendingApplied(sheet(), command.index),
      reason: JSON.stringify(command),
    };
    sheet.set(next);
    return { ok: { type: "changeset", changeset: next } };
  }
  if (command.type === "get_onboarding_status") {
    const last =
      mode === "onboard-last"
        ? { changeset: ONBOARD_CHANGESET_ID, ran_at_ms: ONBOARD_RAN_AT_MS }
        : null;
    return { ok: { type: "onboarding_status", last } };
  }
  if (command.type === "get_onboarding_findings") {
    return { ok: { type: "onboarding_findings", findings: sampleFindings(command.id) } };
  }
  if (command.type === "onboard_project") {
    if (mode === "onboard-fail") {
      return { fail: "scan failed" };
    }
    return { ok: { type: "onboarding", findings: sampleFindings() } };
  }
  if (command.type === "get_autonomy") {
    return autonomyOk();
  }
  if (command.type === "send_to_coordinator") {
    return { ok: { type: "prompt_delivery", delivery: { type: "sent" } } };
  }
  return { ok: { type: "changeset", changeset: sheet() } };
}

export function markPendingApplied(
  sheet: ChangesetDto,
  index?: number,
): ChangesetDto {
  return {
    ...sheet,
    items: sheet.items.map((item) => {
      if (item.status !== "pending") {
        return item;
      }
      if (index != null && item.index !== index) {
        return item;
      }
      if (item.kind.type === "import_secrets") {
        // Like the daemon: a legacy `.env` import fails instead of applying.
        return { ...item, status: "failed", error: "Import from .env files was removed." };
      }
      return { ...item, status: "applied", has_undo: true };
    }),
  };
}

function autonomyOk(): { ok: CommandOutput } {
  return {
    ok: {
      type: "autonomy",
      policy: { mode: "semi", max_consecutive_failures: 3, budget: {} },
      state: { kind: "running", since: 1 },
      tokens_used: 0,
      minutes_used: 0,
    },
  };
}
