import { expect, test } from "nsh/test";
import { keepDailyError, parseKeepDaily } from "./keep-daily";

test("parseKeepDaily accepts 1–60 integers", () => {
  expect(parseKeepDaily("1")).toBe(1);
  expect(parseKeepDaily("60")).toBe(60);
  expect(parseKeepDaily("7")).toBe(7);
  expect(parseKeepDaily("0")).toBeNull();
  expect(parseKeepDaily("61")).toBeNull();
  expect(parseKeepDaily("")).toBeNull();
  expect(parseKeepDaily("7.5")).toBeNull();
  expect(parseKeepDaily("abc")).toBeNull();
});

test("keepDailyError messages invalid input", () => {
  expect(keepDailyError("7")).toBeNull();
  expect(keepDailyError("0")).toBe("Enter a number from 1 to 60.");
});
