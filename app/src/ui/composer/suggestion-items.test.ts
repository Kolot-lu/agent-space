import { expect, test } from "nsh/test";
import {
  commandItems,
  mentionAgentItems,
  rankByQuery,
  splitMatch,
} from "./suggestion-items";

test("rankByQuery puts prefix matches first and caps the list", () => {
  const items = commandItems([
    { name: "replan" },
    { name: "plan" },
    { name: "status" },
  ]);
  expect(rankByQuery(items, "plan", 8).map((item) => item.label)).toEqual([
    "plan",
    "replan",
  ]);
  expect(rankByQuery(items, "", 2)).toHaveLength(2);
  expect(rankByQuery(items, "zzz", 8)).toEqual([]);
});

test("rankByQuery ignores case and surrounding spaces", () => {
  const items = mentionAgentItems([{ id: "1", name: "Frontend" }]);
  expect(rankByQuery(items, " FRO ", 6)).toHaveLength(1);
});

test("splitMatch splits around the first match", () => {
  expect(splitMatch("src/i18n/fr.json", "fr")).toEqual({
    before: "src/i18n/",
    match: "fr",
    after: ".json",
  });
  expect(splitMatch("abc", "")).toEqual({ before: "abc", match: "", after: "" });
});

test("items carry kind, id and detail", () => {
  const [agent] = mentionAgentItems([{ id: "7", name: "api", status: "running" }]);
  expect(agent).toEqual({ id: "agent:7", kind: "agent", label: "api", detail: "running" });
});
