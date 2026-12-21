import { expect, test } from "nsh/test";
import {
  findingPlace,
  reviewIsOpen,
  reviewStateLine,
  severityLabel,
  verdictLabel,
} from "./reviewer-copy";

test("state lines and verdict chips use the review copy", () => {
  expect(reviewStateLine({ kind: "pending" })).toBe("Reviewer queued");
  expect(reviewStateLine({ kind: "running", reviewer: "a" })).toBe(
    "Reviewer is checking this task",
  );
  expect(reviewStateLine({ kind: "cancelled" })).toBe("Review cancelled");
  expect(reviewStateLine({ kind: "done", verdict: "approve" })).toBe(null);
  expect(verdictLabel("approve")).toBe("Looks good");
  expect(verdictLabel("request_changes")).toBe("Changes requested");
});

test("severity labels and file locations", () => {
  expect(severityLabel("blocker")).toBe("Blocker");
  expect(severityLabel("major")).toBe("Major");
  expect(severityLabel("minor")).toBe("Minor");
  expect(severityLabel("nit")).toBe("Nit");
  expect(findingPlace("src/lib.rs", 3)).toBe("src/lib.rs:3");
  expect(findingPlace("src/lib.rs", undefined)).toBe("src/lib.rs");
  expect(findingPlace(undefined, 3)).toBe(null);
  expect(reviewIsOpen({ kind: "pending" })).toBe(true);
  expect(reviewIsOpen({ kind: "done", verdict: "approve" })).toBe(false);
});
