import { expect, test } from "nsh/test";
import type { ProviderSetupStatus } from "../../generated";
import { resolveStartScreen } from "./start-screen";

const status = (state: string): ProviderSetupStatus[] =>
  [{ provider: "claude", state, found: [] }] as unknown as ProviderSetupStatus[];

const base = { welcomeSeen: true, statuses: status("ready"), loading: false, unreachable: false };

test("a returning user with a ready provider opens Projects", () => {
  expect(resolveStartScreen(base)).toBe("projects");
});

test("first launch shows the welcome screen", () => {
  expect(resolveStartScreen({ ...base, welcomeSeen: false })).toBe("welcome");
});

test("no connected provider shows the welcome screen", () => {
  expect(resolveStartScreen({ ...base, statuses: status("not_installed") })).toBe("welcome");
});

test("nothing is decided while loading, so the welcome screen does not flash", () => {
  expect(resolveStartScreen({ ...base, statuses: null, loading: true })).toBe("pending");
  expect(resolveStartScreen({ ...base, welcomeSeen: null })).toBe("pending");
});

test("an unreachable daemon or failed load shows the welcome screen", () => {
  expect(resolveStartScreen({ ...base, unreachable: true, statuses: null, loading: true })).toBe("welcome");
  expect(resolveStartScreen({ ...base, statuses: null })).toBe("welcome");
});
