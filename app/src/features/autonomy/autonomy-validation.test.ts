import { expect, test } from "nsh/test";
import {
  draftFromPolicy,
  failuresError,
  minutesBudgetError,
  parseTokenBudget,
  policyFromDraft,
  tokenBudgetError,
} from "./autonomy-validation";

test("parseTokenBudget accepts 5M, 500k and rejects 0 and garbage", () => {
  expect(parseTokenBudget("5M")).toBe(5_000_000);
  expect(parseTokenBudget("500k")).toBe(500_000);
  expect(parseTokenBudget("0")).toBe(null);
  expect(parseTokenBudget("nope")).toBe(null);
  expect(tokenBudgetError("5M")).toBe(null);
  expect(tokenBudgetError("0")).not.toBe(null);
  expect(tokenBudgetError("nope")).not.toBe(null);
});

test("failure and minutes bounds", () => {
  expect(failuresError("1")).toBe(null);
  expect(failuresError("10")).toBe(null);
  expect(failuresError("0")).not.toBe(null);
  expect(failuresError("11")).not.toBe(null);
  expect(minutesBudgetError("1")).toBe(null);
  expect(minutesBudgetError("10080")).toBe(null);
  expect(minutesBudgetError("0")).not.toBe(null);
  expect(minutesBudgetError("10081")).not.toBe(null);
});

test("draftFromPolicy shows compact token budgets that round-trip", () => {
  const draft = draftFromPolicy({
    mode: "semi",
    max_consecutive_failures: 3,
    budget: { max_tokens: 5_000_000 },
  });
  expect(draft.tokensOn).toBe(true);
  expect(draft.tokensText).toBe("5M");
  expect(policyFromDraft(draft)?.budget.max_tokens).toBe(5_000_000);
});
