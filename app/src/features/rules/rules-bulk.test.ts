import { expect, test } from "nsh/test";
import type { Agent, RuleView } from "../../generated";
import { TRIAGE_INLINE_LIMIT, hasLiveCoordinator, triagePrompt } from "./rules-bulk";

function rule(n: number): RuleView {
  return { record_id: `rule-${n}`, title: `Rule ${n}` } as RuleView;
}

test("triage prompt lists ids and titles for a few proposals", () => {
  const text = triagePrompt([rule(1), rule(2)]);
  expect(text).toContain("the 2 proposed rules");
  expect(text).toContain("- rule-1: Rule 1");
  expect(text).toContain("review_rule_proposals");
  expect(text).toContain("I can undo the batch");
  expect(text).not.toContain("list_rule_proposals");
  expect(text).toContain("selectors");
});

test("triage prompt points at list_rule_proposals when there are many", () => {
  const many = Array.from({ length: TRIAGE_INLINE_LIMIT + 1 }, (_, n) => rule(n));
  const text = triagePrompt(many);
  expect(text).toContain("read the list_rule_proposals summary");
  expect(text).toContain("selectors");
  expect(text).not.toContain("- rule-0: Rule 0");
});

test("a stopped or failed coordinator does not count as running", () => {
  const coord = (type: string) =>
    ({ kind: "coordinator", status: { type } }) as unknown as Agent;
  expect(hasLiveCoordinator([coord("asleep")])).toBe(true);
  expect(hasLiveCoordinator([coord("stopped")])).toBe(false);
  expect(hasLiveCoordinator([coord("failed")])).toBe(false);
  expect(hasLiveCoordinator([])).toBe(false);
});
