import { expect, test } from "nsh/test";
import { budgetGbText, parseBudgetGb } from "./build-budget";

const GIB = 1024 * 1024 * 1024;

test("the budget input takes positive numbers of GB only", () => {
  expect(parseBudgetGb(" 30 ")).toBe(30 * GIB);
  expect(parseBudgetGb("1.5")).toBe(1.5 * GIB);
  expect(parseBudgetGb("1,5")).toBe(1.5 * GIB);
  for (const bad of ["", "  ", "0", "0.0", "-3", "abc", "3 GB", "1e3", "Infinity"]) {
    expect(parseBudgetGb(bad)).toBe(null);
  }
  expect(budgetGbText(92 * GIB)).toBe("92");
});
