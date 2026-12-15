import { expect, test } from "nsh/test";
import type { Event, Project } from "../generated";
import { createProjectIconCache, type ProjectIconCache } from "./project-icon-cache";
import { exchange, openedClient } from "./fake-client";
import type { DaemonClient } from "./client";
import type { FakeWebSocket } from "./fake-socket";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";

const SAMPLE: Project = {
  id: PROJECT_ID,
  name: "shop-api",
  created_at: 1,
  root: "/tmp/shop-api",
  icon: { kind: "image", url: "kas-data://projects/x/icon.png" },
  isolation: "worktrees",
  coordinator_can_edit_identity: true,
  repos: [],
};

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function requestCount(socket: { readonly sent: string[] }): number {
  return socket.sent.filter((raw) => {
    try {
      return (JSON.parse(raw) as { type?: string }).type === "request";
    } catch {
      return false;
    }
  }).length;
}

async function resolveIcon(
  socket: FakeWebSocket,
  pending: Promise<string | null>,
  dataBase64: string,
): Promise<string | null> {
  await exchange(socket, pending, {
    status: "success",
    output: { type: "project_icon", mime: "image/png", data_base64: dataBase64 },
  });
  return pending;
}

async function assertIconReloadAfterEvent(
  client: DaemonClient,
  socket: FakeWebSocket,
  cache: ProjectIconCache,
  event: Event,
  nextBase64: string,
): Promise<void> {
  const stop = cache.bindEvents(client);
  const first = cache.getDataUrl(PROJECT_ID);
  await expect(resolveIcon(socket, first, "abc")).resolves.toBe(
    "data:image/png;base64,abc",
  );
  const afterFirst = requestCount(socket);
  socket.simulateMessage(JSON.stringify({ type: "event", event }));
  await wait(10);
  const again = cache.getDataUrl(PROJECT_ID);
  await wait(10);
  expect(requestCount(socket)).toBe(afterFirst + 1);
  await expect(resolveIcon(socket, again, nextBase64)).resolves.toBe(
    `data:image/png;base64,${nextBase64}`,
  );
  stop();
}

test("project icon cache reuses the first request for the same id", async () => {
  const { client, socket } = await openedClient();
  const cache = createProjectIconCache(client);
  const before = requestCount(socket);
  const first = cache.getDataUrl(PROJECT_ID);
  await wait(10);
  expect(requestCount(socket)).toBe(before + 1);
  const second = cache.getDataUrl(PROJECT_ID);
  expect(requestCount(socket)).toBe(before + 1);
  await expect(resolveIcon(socket, first, "abc")).resolves.toBe(
    "data:image/png;base64,abc",
  );
  await expect(second).resolves.toBe("data:image/png;base64,abc");
  client.dispose();
});

test("identity events clear the cached icon for that project", async () => {
  const { client, socket } = await openedClient();
  const cache = createProjectIconCache(client);
  await assertIconReloadAfterEvent(
    client,
    socket,
    cache,
    { type: "project_identity_changed_by_coordinator", project: SAMPLE },
    "xyz",
  );
  client.dispose();
});

test("project_saved also invalidates the icon cache", async () => {
  const { client, socket } = await openedClient();
  const cache = createProjectIconCache(client);
  await assertIconReloadAfterEvent(
    client,
    socket,
    cache,
    { type: "project_saved", project: SAMPLE },
    "def",
  );
  client.dispose();
});
