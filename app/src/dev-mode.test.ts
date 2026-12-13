import { expect, test } from "nsh/test";
import { isDevMode } from "./dev-mode";

test("isDevMode is true only when KAS_DEV is 1", () => {
  expect(isDevMode({ KAS_DEV: "1" })).toBe(true);
  expect(isDevMode({ KAS_DEV: "0" })).toBe(false);
  expect(isDevMode({})).toBe(false);
});
