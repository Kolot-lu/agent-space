import { expect, test } from "nsh/test";
import type { ProviderSetupStatus } from "../../generated";
import { setupBadge } from "./card-state";

const card = (checking?: boolean): ProviderSetupStatus => ({
  provider: "claude",
  state: "needs_sign_in",
  found: [],
  ...(checking == null ? {} : { checking }),
});

test("a card whose API key is still being checked says so", () => {
  expect(setupBadge(card(true))).toEqual({ status: "running", label: "Checking…" });
});

test("a settled card shows its state", () => {
  expect(setupBadge(card())).toEqual({ status: "waiting", label: "Needs sign-in" });
  expect(setupBadge(card(false))).toEqual({ status: "waiting", label: "Needs sign-in" });
});
