import { expect, test } from "nsh/test";
import { groupIsOpen } from "./secrets-groups";

test("small groups start open, big groups collapsed", () => {
  expect(groupIsOpen(undefined, 10)).toBe(true);
  expect(groupIsOpen(undefined, 11)).toBe(false);
});

test("an explicit choice wins over the size default", () => {
  expect(groupIsOpen(true, 145)).toBe(true);
  expect(groupIsOpen(false, 2)).toBe(false);
});
