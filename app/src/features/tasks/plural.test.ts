import { expect, test } from "nsh/test";
import { countLabel } from "./plural";

test("countLabel uses singular and plural forms", () => {
  expect(countLabel(1, "file", "files")).toBe("1 file");
  expect(countLabel(0, "file", "files")).toBe("0 files");
  expect(countLabel(3, "file", "files")).toBe("3 files");
  expect(countLabel(1, "uncommitted file", "uncommitted files")).toBe(
    "1 uncommitted file",
  );
});
