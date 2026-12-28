import { expect, test } from "nsh/test";
import type { ProviderSetupStatus } from "../../generated";
import { adapterSize, setupBadge } from "./card-state";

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

test("a chosen CLI without the adapter says a download is needed", () => {
  const status: ProviderSetupStatus = {
    ...card(),
    state: "problem",
    adapter_download: { bytes: 230_400_000 },
  };
  expect(setupBadge(status)).toEqual({ status: "waiting", label: "Needs download" });
  expect(adapterSize(status)).toBe("231 MB");
  expect(adapterSize({ ...status, adapter_download: {} })).toBe(undefined);
});
