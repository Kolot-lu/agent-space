import { signal } from "nsh";
import { expect, test } from "nsh/test";
import type { ConnStatus } from "../api";
import type { ProviderSetupStatus } from "../generated";
import { createStartScreen } from "./start-screen-session";

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

function setup(stored: string | null = "yes") {
  const screen = signal<string>("starting");
  const status = signal<ConnStatus>("idle");
  const daemonMissing = signal<string | null>(null);
  const statuses = signal<ProviderSetupStatus[] | null>(null);
  const loading = signal(true);
  const refreshed: string[] = [];
  const writes: string[] = [];
  const start = createStartScreen({
    screen,
    status,
    daemonMissing,
    providerSetup: { statuses, loading },
    storage: {
      getItem: async () => stored,
      setItem: async (_key, value) => void writes.push(value),
    },
    refreshProjects: () => void refreshed.push("projects"),
  });
  return { screen, status, daemonMissing, statuses, loading, refreshed, writes, start };
}

test("a session that never connects leaves Starting when the connection errors", async () => {
  const t = setup();
  await flush();
  expect(t.screen()).toBe("starting");
  t.start.observe(t.status).set("error");
  expect(t.screen()).toBe("welcome");
});

test("a connection that closes leaves Starting", async () => {
  const t = setup();
  await flush();
  t.start.observe(t.status).set("closed");
  expect(t.screen()).toBe("welcome");
});

test("daemonMissing set later leaves Starting, even before storage answered", () => {
  const t = setup();
  t.start.observe(t.daemonMissing).set("install the daemon");
  expect(t.screen()).toBe("welcome");
});

test("a returning user with a ready provider opens Projects", async () => {
  const t = setup("yes");
  await flush();
  t.statuses.set([{ provider: "claude", state: "ready", found: [] }] as unknown as ProviderSetupStatus[]);
  t.loading.set(false);
  t.start.settle();
  expect(t.screen()).toBe("projects");
  expect(t.refreshed).toEqual(["projects"]);
});

test("first launch shows the welcome screen and Continue remembers it", async () => {
  const t = setup(null);
  await flush();
  t.statuses.set([{ provider: "claude", state: "ready", found: [] }] as unknown as ProviderSetupStatus[]);
  t.loading.set(false);
  t.start.settle();
  expect(t.screen()).toBe("welcome");
  t.start.markSeen();
  expect(t.writes).toEqual(["yes"]);
});
