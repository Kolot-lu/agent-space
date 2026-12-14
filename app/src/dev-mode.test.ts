import { expect, test } from "nsh/test";
import { isDevMode, visibleProviders } from "./dev-mode";

test("isDevMode is true only when KAS_DEV is 1", () => {
  expect(isDevMode({ KAS_DEV: "1" })).toBe(true);
  expect(isDevMode({ KAS_DEV: "0" })).toBe(false);
  expect(isDevMode({})).toBe(false);
});

test("visibleProviders hides fake outside developer mode", () => {
  const list = [{ id: "claude" }, { id: "fake" }, { id: "cursor" }];
  expect(visibleProviders(list, {}).map((item) => item.id)).toEqual(["claude", "cursor"]);
  expect(visibleProviders(list, { KAS_DEV: "0" }).map((item) => item.id)).toEqual([
    "claude",
    "cursor",
  ]);
  expect(visibleProviders(list, { KAS_DEV: "1" }).map((item) => item.id)).toEqual([
    "claude",
    "fake",
    "cursor",
  ]);
  expect(visibleProviders([{ id: "fake" } as const], {}).map((item) => item.id)).toEqual([]);
});
