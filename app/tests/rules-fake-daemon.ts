import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import { SAMPLE_PROJECT_ID } from "../src/api/sample-project";
import type { ClientMessage, Command, ServerMessage } from "../src/generated";
import { SAMPLE_AGENTS } from "../src/features/workspace";
import { samplePlanOverview } from "./plan-sample";
import { sampleHistory } from "./rules-sample";
import {
  RULES_FAKE_SETTINGS,
  approveFakeRule,
  checkFakeIssues,
  defaultRulesFakeState,
  editFakeRule,
  fakeConflicts,
  fakeFailsNow,
  fakeStale,
  findFakeRule,
  listedRules,
  rejectFakeRule,
  restoreFakeRule,
  retireFakeRule,
  ruleFromInput,
  setFakeChecks,
  undoFakeBatch,
  type RulesFakeState,
} from "./rules-fake-store";
import { handleFakeImport } from "./rules-fake-import";

export type { RulesFakeState };
export { defaultRulesFakeState };

/**
 * In-memory daemon for Rules screen tests.
 */
export function bindRulesFakeDaemon(options: {
  readonly socket: FakeWebSocket;
  readonly state: RulesFakeState;
  readonly onCommand?: (command: Command) => void;
}): {
  pushRulesChanged: () => void;
} {
  const { socket, state } = options;

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function replyOk(id: number, output: object): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output: output as never },
    });
  }

  function replyFail(id: number, message: string): void {
    reply({
      type: "response",
      id,
      outcome: {
        status: "failure",
        error: { code: "bad_request", message },
      },
    });
  }

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    handleClientMessage(data);
  };

  function handleClientMessage(raw: string): void {
    let message: ClientMessage;
    try {
      message = JSON.parse(raw) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      return;
    }
    if (message.type !== "request") {
      return;
    }
    options.onCommand?.(message.command);
    handleCommand(message.id, message.command);
  }

  function handleCommand(id: number, command: Command): void {
    if (handleCatalog(id, command) || handleLists(id, command)) {
      return;
    }
    handleMutation(id, command);
  }

  function handleCatalog(id: number, command: Command): boolean {
    if (command.type === "list_agents") {
      const agents = state.noCoordinator
        ? SAMPLE_AGENTS.filter((agent) => agent.kind !== "coordinator")
        : SAMPLE_AGENTS;
      replyOk(id, { type: "agents", agents });
      return true;
    }
    if (command.type === "get_plan_overview") {
      replyOk(id, { type: "plan_overview", overview: samplePlanOverview() });
      return true;
    }
    if (command.type === "get_model_settings") {
      replyOk(id, { type: "model_settings", settings: RULES_FAKE_SETTINGS });
      return true;
    }
    return false;
  }

  function handleLists(id: number, command: Command): boolean {
    if (command.type === "list_rules") {
      replyOk(id, {
        type: "rules",
        rules: listedRules(state, command.statuses, command.tag),
      });
      return true;
    }
    if (command.type === "get_rule") {
      const found = findFakeRule(state, command.rule_id);
      if (found == null) {
        replyFail(id, "Rule not found.");
        return true;
      }
      replyOk(id, {
        type: "rule",
        rule: found,
        history: sampleHistory(found),
      });
      return true;
    }
    if (command.type === "list_rule_conflicts") {
      replyOk(id, { type: "rule_conflicts", pairs: fakeConflicts(state) });
      return true;
    }
    if (command.type === "list_stale_rules") {
      replyOk(id, { type: "stale_rules", rules: fakeStale(state) });
      return true;
    }
    if (command.type === "get_last_rule_batch") {
      replyOk(id, { type: "last_rule_batch", batch: state.lastBatch ?? null });
      return true;
    }
    if (command.type === "check_rule") {
      replyOk(id, {
        type: "rule_issues",
        issues: checkFakeIssues(state, command.input, command.exclude),
      });
      return true;
    }
    return handleFakeImport(id, command, state, {
      ok: replyOk,
      fail: replyFail,
      changed: pushRulesChanged,
    });
  }

  function handleMutation(id: number, command: Command): void {
    if (command.type === "add_rule") {
      if (command.input.title.trim() === "") {
        replyFail(id, "Title is required.");
        return;
      }
      const created = ruleFromInput(command.input, "active");
      state.active = [created, ...state.active];
      replyOk(id, { type: "rule", rule: created, history: [] });
      return;
    }
    if (command.type === "send_to_coordinator") {
      replyOk(id, { type: "prompt_delivery", delivery: { type: "sent" } });
      return;
    }
    if (command.type === "approve_rule") {
      if (fakeFailsNow(state, "approve")) {
        replyFail(id, "Rule store is busy.");
        return;
      }
      const next = approveFakeRule(state, command.rule_id, command.edit);
      if (next == null) {
        replyFail(id, "Proposal not found.");
        return;
      }
      replyOk(id, { type: "rule", rule: next, history: [] });
      return;
    }
    if (command.type === "reject_rule") {
      if (fakeFailsNow(state, "reject")) {
        replyFail(id, "Rule store is busy.");
        return;
      }
      rejectFakeRule(state, command.rule_id);
      replyOk(id, { type: "done" });
      return;
    }
    if (command.type === "restore_rule") {
      const next = restoreFakeRule(state, command.rule_id);
      if (next == null) {
        replyFail(id, "Only a retired rule can be restored.");
        return;
      }
      replyOk(id, { type: "rule", rule: next, history: [] });
      return;
    }
    if (command.type === "undo_rule_batch") {
      if (state.lastBatch?.batch_id !== command.batch_id) {
        replyFail(id, "Rule batch not found.");
        return;
      }
      const restored = undoFakeBatch(state);
      replyOk(id, { type: "rule_batch_undone", restored, skipped: 0 });
      pushRulesChanged();
      return;
    }
    if (command.type === "edit_rule") {
      const next = editFakeRule(state, command.rule_id, command.input);
      if (next == null) {
        replyFail(id, "Rule not found.");
        return;
      }
      replyOk(id, { type: "rule", rule: next, history: [] });
      return;
    }
    if (command.type === "retire_rule") {
      retireFakeRule(state, command.rule_id);
      replyOk(id, { type: "done" });
      return;
    }
    if (command.type === "set_rule_checks") {
      const next = setFakeChecks(state, command.rule_id, command.checks);
      if (typeof next === "string") {
        replyFail(id, next);
        return;
      }
      replyOk(id, { type: "rule", rule: next, history: [] });
      pushRulesChanged();
      return;
    }
    if (command.type === "confirm_rule") {
      replyOk(id, { type: "done" });
    }
  }

  function pushRulesChanged(): void {
    reply({
      type: "event",
      event: { type: "rules_changed", project_id: SAMPLE_PROJECT_ID },
    } as ServerMessage);
  }

  return { pushRulesChanged };
}
