import { expect, test } from "nsh/test";
import { sortNeedsYou, type NeedsYouItem } from "./needs-you";

const item = (key: string, at: number, kind: "permission" | "question", deviceName: string): NeedsYouItem => ({
  key,
  device: deviceName,
  deviceName,
  project: "p",
  projectName: "shop",
  kind,
  agent: "a",
  text: key,
  at,
});

test("the longest waiting item comes first, permissions before questions on ties", () => {
  const sorted = sortNeedsYou([
    item("q-new", 30, "question", "vps"),
    item("q-tie", 10, "question", "vps"),
    item("p-tie", 10, "permission", "home"),
    item("p-old", 5, "permission", "vps"),
  ]);
  expect(sorted.map((i) => i.key)).toEqual(["p-old", "p-tie", "q-tie", "q-new"]);
});

test("ties on kind fall back to device name", () => {
  const sorted = sortNeedsYou([item("b", 1, "permission", "zeta"), item("a", 1, "permission", "alpha")]);
  expect(sorted.map((i) => i.deviceName)).toEqual(["alpha", "zeta"]);
});
