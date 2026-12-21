import { expect, test } from "nsh/test";

/** Heading is shown only when there are two or more checkouts. */
function shouldShowCheckpointRepoHeading(repoCount: number): boolean {
  return repoCount > 1;
}

test("one checkout has no checkpoint repo heading", () => {
  expect(shouldShowCheckpointRepoHeading(1)).toBe(false);
});

test("two checkouts show checkpoint repo headings", () => {
  expect(shouldShowCheckpointRepoHeading(2)).toBe(true);
});
