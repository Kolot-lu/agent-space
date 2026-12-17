import { expect, test } from "nsh/test";
import os from "os";
import { displayHomePath } from "./display-path";

test("displayHomePath replaces the home prefix with ~", () => {
  const home = os.homedir();
  expect(displayHomePath(`${home}/code/shop-api`)).toBe("~/code/shop-api");
  expect(displayHomePath(home)).toBe("~");
  expect(displayHomePath("/tmp/other")).toBe("/tmp/other");
});
