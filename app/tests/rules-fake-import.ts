import type { Command, RuleInput, RuleView } from "../src/generated";
import {
  sampleExportFiles,
  sampleImportPreview,
  sampleImportSources,
} from "./rules-import-sample";
import { ruleFromInput, type RulesFakeState } from "./rules-fake-store";

export type FakeReply = {
  readonly ok: (id: number, output: object) => void;
  readonly fail: (id: number, message: string) => void;
  readonly changed: () => void;
};

/** Import / export commands for the Rules fake daemon. */
export function handleFakeImport(
  id: number,
  command: Command,
  state: RulesFakeState,
  reply: FakeReply,
): boolean {
  if (command.type === "list_rule_import_sources") {
    reply.ok(id, {
      type: "rule_import_sources",
      sources: state.importSources ?? sampleImportSources(),
    });
    return true;
  }
  if (command.type === "preview_rule_import") {
    const preview = sampleImportPreview(command.path);
    if (preview == null) {
      reply.fail(id, "That file is not an import source.");
      return true;
    }
    reply.ok(id, { type: "rule_import_preview", preview });
    return true;
  }
  if (command.type === "import_rules") {
    return applyImport(id, command.rules, state, reply);
  }
  if (command.type === "export_rules") {
    reply.ok(id, {
      type: "rule_export",
      files: sampleExportFiles(command.format),
    });
    return true;
  }
  return false;
}

function applyImport(
  id: number,
  rules: readonly RuleInput[],
  state: RulesFakeState,
  reply: FakeReply,
): boolean {
  if (state.importError != null && state.importError !== "") {
    reply.fail(id, state.importError);
    return true;
  }
  if (rules.length === 0) {
    reply.fail(id, "Select at least one rule.");
    return true;
  }
  const created: RuleView[] = rules.map((input) => ({
    ...ruleFromInput(input, "active"),
    source: "import",
    reason: input.reason,
  }));
  state.active = [...created, ...state.active];
  reply.ok(id, { type: "rules", rules: created });
  reply.changed();
  return true;
}
