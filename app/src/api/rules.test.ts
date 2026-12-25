import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import {
  addRule,
  approveRule,
  checkRule,
  confirmRule,
  editRule,
  getRule,
  listRuleConflicts,
  listRules,
  listStaleRules,
  rejectRule,
  restoreRule,
  retireRule,
  setRuleChecks,
} from "./rules";
import type { RuleInput, RuleView } from "../generated";
import { SAMPLE_PROJECT_ID } from "./sample-project";

const RULE_ID = "55555555-5555-4555-8555-555555555555";

const INPUT: RuleInput = {
  title: "Squash merges only",
  body: "Use squash merges",
  scope: { type: "project" },
  tags: ["git"],
};

const RULE: RuleView = {
  record_id: RULE_ID,
  title: "Squash merges only",
  body: "Use squash merges",
  tags: ["git"],
  status: "active",
  scope: { type: "project" },
  source: "user",
  proposed_by: { type: "user" },
  enforced_by: [],
  created_at: 0,
  updated_at: 0,
};

test("rule read commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const listPending = listRules(client, {
    projectId: SAMPLE_PROJECT_ID,
    statuses: ["active"],
    tag: "git",
    scope: { type: "project" },
  });
  const listCommand = await exchange(socket, listPending, {
    status: "success",
    output: { type: "rules", rules: [RULE] },
  });
  expect(listCommand).toEqual({
    type: "list_rules",
    project_id: SAMPLE_PROJECT_ID,
    statuses: ["active"],
    tag: "git",
    scope: { type: "project" },
  });

  const getPending = getRule(client, SAMPLE_PROJECT_ID, RULE_ID);
  const getCommand = await exchange(socket, getPending, {
    status: "success",
    output: {
      type: "rule",
      rule: RULE,
      history: [
        {
          id: RULE_ID,
          body: "Use squash merges",
          author: { type: "user" },
          created_at: 0,
          status: "active",
        },
      ],
    },
  });
  expect(getCommand).toEqual({
    type: "get_rule",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
  });

  const stalePending = listStaleRules(client, SAMPLE_PROJECT_ID);
  const staleCommand = await exchange(socket, stalePending, {
    status: "success",
    output: { type: "stale_rules", rules: [] },
  });
  expect(staleCommand).toEqual({
    type: "list_stale_rules",
    project_id: SAMPLE_PROJECT_ID,
  });

  const conflictPending = listRuleConflicts(client, SAMPLE_PROJECT_ID);
  const conflictCommand = await exchange(socket, conflictPending, {
    status: "success",
    output: { type: "rule_conflicts", pairs: [] },
  });
  expect(conflictCommand).toEqual({
    type: "list_rule_conflicts",
    project_id: SAMPLE_PROJECT_ID,
  });

  const checkPending = checkRule(client, {
    projectId: SAMPLE_PROJECT_ID,
    input: INPUT,
    exclude: RULE_ID,
  });
  const checkCommand = await exchange(socket, checkPending, {
    status: "success",
    output: { type: "rule_issues", issues: [] },
  });
  expect(checkCommand).toEqual({
    type: "check_rule",
    project_id: SAMPLE_PROJECT_ID,
    input: INPUT,
    exclude: RULE_ID,
  });
});

test("rule write commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const addPending = addRule(client, SAMPLE_PROJECT_ID, INPUT);
  const addCommand = await exchange(socket, addPending, {
    status: "success",
    output: { type: "rule", rule: RULE, history: [] },
  });
  expect(addCommand).toEqual({
    type: "add_rule",
    project_id: SAMPLE_PROJECT_ID,
    input: INPUT,
  });

  const approvePending = approveRule(client, {
    projectId: SAMPLE_PROJECT_ID,
    ruleId: RULE_ID,
    edit: INPUT,
  });
  const approveCommand = await exchange(socket, approvePending, {
    status: "success",
    output: { type: "rule", rule: RULE, history: [] },
  });
  expect(approveCommand).toEqual({
    type: "approve_rule",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
    edit: INPUT,
  });

  const rejectPending = rejectRule(client, {
    projectId: SAMPLE_PROJECT_ID,
    ruleId: RULE_ID,
    reason: "no",
  });
  const rejectCommand = await exchange(socket, rejectPending, {
    status: "success",
    output: { type: "done" },
  });
  expect(rejectCommand).toEqual({
    type: "reject_rule",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
    reason: "no",
  });

  const restorePending = restoreRule(client, SAMPLE_PROJECT_ID, RULE_ID);
  const restoreCommand = await exchange(socket, restorePending, {
    status: "success",
    output: { type: "rule", rule: RULE, history: [] },
  });
  expect(restoreCommand).toEqual({
    type: "restore_rule",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
  });

  const editPending = editRule(client, SAMPLE_PROJECT_ID, RULE_ID, INPUT);
  const editCommand = await exchange(socket, editPending, {
    status: "success",
    output: { type: "rule", rule: RULE, history: [] },
  });
  expect(editCommand).toEqual({
    type: "edit_rule",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
    input: INPUT,
  });

  const retirePending = retireRule(client, {
    projectId: SAMPLE_PROJECT_ID,
    ruleId: RULE_ID,
  });
  const retireCommand = await exchange(socket, retirePending, {
    status: "success",
    output: { type: "done" },
  });
  expect(retireCommand).toEqual({
    type: "retire_rule",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
  });

  const confirmPending = confirmRule(client, SAMPLE_PROJECT_ID, RULE_ID);
  const confirmCommand = await exchange(socket, confirmPending, {
    status: "success",
    output: { type: "done" },
  });
  expect(confirmCommand).toEqual({
    type: "confirm_rule",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
  });

  const checksPending = setRuleChecks(client, SAMPLE_PROJECT_ID, RULE_ID, [
    { kind: "daemon", reference: "tests_pass" },
  ]);
  const checksCommand = await exchange(socket, checksPending, {
    status: "success",
    output: { type: "rule", rule: RULE, history: [] },
  });
  expect(checksCommand).toEqual({
    type: "set_rule_checks",
    project_id: SAMPLE_PROJECT_ID,
    rule_id: RULE_ID,
    checks: [{ kind: "daemon", reference: "tests_pass" }],
  });
});
