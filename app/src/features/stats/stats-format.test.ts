import { expect, test } from "nsh/test";
import { formatActiveDuration } from "./stats-format";

test("formatActiveDuration uses minutes, hours and an em dash", () => {
  expect(formatActiveDuration(null)).toBe("—");
  expect(formatActiveDuration(31 * 60_000)).toBe("31m");
  expect(formatActiveDuration(80 * 60_000)).toBe("1h 20m");
  expect(formatActiveDuration(185 * 60_000)).toBe("3h 05m");
});
