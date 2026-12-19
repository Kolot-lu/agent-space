import { expect, test } from "nsh/test";
import { formatByteSize } from "./format-size";

test("formatByteSize rounds to B / KB / MB", () => {
  expect(formatByteSize(500)).toBe("500 B");
  expect(formatByteSize(2048)).toBe("2 KB");
  expect(formatByteSize(240_000)).toBe("234 KB");
  expect(formatByteSize(48 * 1024 * 1024)).toBe("48 MB");
  expect(formatByteSize(4.5 * 1024 * 1024)).toBe("4.5 MB");
});
