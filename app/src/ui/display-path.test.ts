import { expect, test } from "nsh/test";
import os from "os";
import { displayHomePath, displayProjectPath } from "./display-path";

test("displayHomePath replaces the home prefix with ~", () => {
  const home = os.homedir();
  expect(displayHomePath(`${home}/code/shop-api`)).toBe("~/code/shop-api");
  expect(displayHomePath(home)).toBe("~");
  expect(displayHomePath("/tmp/other")).toBe("/tmp/other");
});

test("a remote path is shown as given, never shortened with this laptop's home", () => {
  const home = os.homedir();
  expect(displayProjectPath(`${home}/code/shop-api`, "vps-hetzner")).toBe(`${home}/code/shop-api`);
  expect(displayProjectPath(`${home}/code/shop-api`)).toBe("~/code/shop-api");
});
