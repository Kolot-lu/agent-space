import { expect, test } from "nsh/test";
import type { ProviderSetupStatus } from "../../generated";
import { foundSentence } from "./card-body-found";

const base: ProviderSetupStatus = { provider: "opencode", state: "found", found: [] };

test("unknown version and account are left out of the sentence", () => {
  expect(foundSentence("opencode", base)).toBe("We found opencode already installed.");
});

test("a generic signed-in account is not announced", () => {
  expect(foundSentence("opencode", { ...base, account: {} })).toBe(
    "We found opencode already installed.",
  );
});

test("version and account appear when known", () => {
  const status = { ...base, version: "1.2.3", account: { email: "a@b.c", plan: "Pro" } };
  expect(foundSentence("opencode", status)).toBe(
    "We found opencode already installed · version 1.2.3, signed in as a@b.c · Pro",
  );
  expect(foundSentence("opencode", { ...base, version: "1.2.3" })).toBe(
    "We found opencode already installed · version 1.2.3",
  );
});
