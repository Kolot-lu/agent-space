import { expect, test } from "nsh/test";
import {
  activeNewIds,
  emptyLiveMarks,
  liveBannerVisible,
  noteArrivals,
} from "./plan-live";

test("New marks and the live banner last about 10 seconds", () => {
  const first = noteArrivals(
    new Set(["a"]),
    [
      { id: "a", title: "Shop API" },
      { id: "b", title: "Dashboard" },
    ],
    1_000,
    emptyLiveMarks(),
  );
  expect([...activeNewIds(first, 1_000)]).toEqual(["b"]);
  expect(liveBannerVisible(first, 1_000)).toBe(true);
  expect(activeNewIds(first, 10_999).has("b")).toBe(true);
  expect(liveBannerVisible(first, 10_999)).toBe(true);
  expect(activeNewIds(first, 11_000).has("b")).toBe(false);
  expect(liveBannerVisible(first, 11_000)).toBe(false);
});

test("the first snapshot is not marked New", () => {
  const marks = noteArrivals(
    new Set(),
    [{ id: "a", title: "Shop API" }],
    0,
    emptyLiveMarks(),
  );
  expect(activeNewIds(marks, 0).size).toBe(0);
  expect(liveBannerVisible(marks, 0)).toBe(false);
});
