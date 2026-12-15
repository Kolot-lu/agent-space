import { expect, test } from "nsh/test";
import { autoNameFromPath, shouldPrefillName } from "./name-prefill";

test("shouldPrefillName when empty or still the previous auto name", () => {
  expect(shouldPrefillName("", null)).toBe(true);
  expect(shouldPrefillName("  ", "demo")).toBe(true);
  expect(shouldPrefillName("demo", "demo")).toBe(true);
  expect(shouldPrefillName("My App", "demo")).toBe(false);
  expect(shouldPrefillName("My App", null)).toBe(false);
});

test("autoNameFromPath uses the folder basename", () => {
  expect(autoNameFromPath("/tmp/payments-gateway")).toBe("payments-gateway");
  expect(autoNameFromPath("/tmp/payments-gateway/")).toBe("payments-gateway");
});
