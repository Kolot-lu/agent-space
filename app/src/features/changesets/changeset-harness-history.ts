import type { ChangesetDto, Command } from "../../generated";
import type { FakeReply } from "./changeset-fake-client";
import { HISTORY_AGENTS } from "./changeset-fixtures";

export function isHistoryMode(mode: string): boolean {
  return (
    mode === "history" ||
    mode === "history-shot" ||
    mode === "nav" ||
    mode === "nav-empty"
  );
}

export function answerHistory(
  command: Command,
  sheets: {
    (): ChangesetDto[];
    set: (value: ChangesetDto[]) => void;
  },
): FakeReply {
  if (command.type === "list_changesets") {
    const rows = command.open_only
      ? sheets().filter((sheet) =>
          sheet.items.some((item) => item.status === "pending"),
        )
      : sheets();
    return { ok: { type: "changesets", changesets: rows } };
  }
  if (command.type === "list_agents") {
    return { ok: { type: "agents", agents: [...HISTORY_AGENTS] } };
  }
  if (command.type === "get_changeset") {
    const found =
      sheets().find((sheet) => sheet.id === command.id) ?? sheets()[0];
    return { ok: { type: "changeset", changeset: found! } };
  }
  if (command.type === "undo_change") {
    const next = sheets().map((sheet) =>
      sheet.id === command.id ? undoSheet(sheet) : sheet,
    );
    sheets.set(next);
    const updated = next.find((sheet) => sheet.id === command.id) ?? next[0]!;
    return { ok: { type: "changeset", changeset: updated } };
  }
  return { ok: { type: "done" } };
}

function undoSheet(sheet: ChangesetDto): ChangesetDto {
  return {
    ...sheet,
    items: sheet.items.map((item) =>
      item.status === "applied" && item.has_undo
        ? { ...item, status: "undone", has_undo: false }
        : item,
    ),
  };
}
