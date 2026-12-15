import { expect, test } from "nsh/test";
import { middleTruncatePath } from "./middle-truncate-path";

test("middleTruncatePath leaves short paths alone", () => {
  expect(middleTruncatePath("/tmp/shop-api")).toBe("/tmp/shop-api");
});

test("middleTruncatePath ellipsizes the middle of long paths", () => {
  const path = "/Users/me/Projects/very/long/nested/path/to/shop-api";
  const out = middleTruncatePath(path, 40);
  expect(out.length).toBe(40);
  expect(out.includes("…")).toBe(true);
  expect(out.startsWith("/Users")).toBe(true);
  expect(out.endsWith("shop-api")).toBe(true);
});
