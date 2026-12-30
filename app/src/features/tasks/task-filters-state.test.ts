import { expect, test } from "nsh/test";
import { parseSavedFilters } from "./task-filters-state";
import { NO_FILTERS } from "./task-filters";

test("a saved selection is read back; damaged text is ignored", () => {
  const saved = { ...NO_FILTERS, phase: "p1", query: "export" };
  expect(parseSavedFilters(JSON.stringify(saved))).toEqual(saved);
  expect(parseSavedFilters(JSON.stringify({ role: "tests" }))).toEqual({ ...NO_FILTERS, role: "tests" });
  expect(parseSavedFilters("{broken")).toBeNull();
  expect(parseSavedFilters(null)).toBeNull();
});
