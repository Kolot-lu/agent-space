import { expect, test } from "nsh/test";
import { formatByteSize } from "./format-size";

test("formatByteSize rounds to B / KB / MB / GB", () => {
  expect(formatByteSize(500)).toBe("500 B");
  expect(formatByteSize(2048)).toBe("2 KB");
  expect(formatByteSize(240_000)).toBe("234 KB");
  expect(formatByteSize(48 * 1024 * 1024)).toBe("48 MB");
  expect(formatByteSize(4.5 * 1024 * 1024)).toBe("4.5 MB");
  expect(formatByteSize(9.1 * 1024 * 1024 * 1024)).toBe("9.1 GB");
  expect(formatByteSize(36 * 1024 * 1024 * 1024)).toBe("36 GB");
  expect(formatByteSize(61 * 1024 * 1024 * 1024)).toBe("61 GB");
});
