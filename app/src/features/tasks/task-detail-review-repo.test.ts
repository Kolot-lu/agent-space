import { expect, test } from "nsh/test";

/** Heading is shown only when there are two or more checkouts. */
export function shouldShowRepoHeading(repoCount: number): boolean {
  return repoCount > 1;
}

test("one checkout has no repo heading", () => {
  expect(shouldShowRepoHeading(1)).toBe(false);
});

test("two checkouts show repo headings", () => {
  expect(shouldShowRepoHeading(2)).toBe(true);
});
