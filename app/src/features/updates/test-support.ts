import { expect, open } from "nsh/test";
import type { App } from "nsh/test";
import type { DaemonClient } from "../../api";
import { startedClient, wait } from "../../api/fake-client";
import type { FakeWebSocket } from "../../api/fake-socket";
import type { UpdateStatus } from "../../generated";
import { createUpdateFake } from "./fake-daemon";
import { createUpdateStore } from "./store";

/** A fake daemon plus a store bound to it, past the first status load. */
export async function boundUpdateStore(initial: UpdateStatus) {
  const fake = createUpdateFake(initial);
  const store = createUpdateStore();
  await wait(20);
  store.bind(fake.client);
  await wait(20);
  return { fake, store };
}

/** A client whose daemon rejected the hello and opened a maintenance session. */
export async function mismatchedClient(serverProtocol: number): Promise<{
  client: DaemonClient;
  socket: FakeWebSocket;
}> {
  const started = await startedClient();
  started.socket.simulateMessage(
    JSON.stringify({ type: "rejected", error: { code: "version_mismatch", message: "protocol differs" } }),
  );
  started.socket.simulateMessage(
    JSON.stringify({
      maintenance_hello: { server_protocol: serverProtocol, daemon_version: "0.7.4", build_id: "b" },
    }),
  );
  return started;
}

/** Opens a screenshot entry (`shot-<name>.tsx`) and waits for `selector`. */
export async function openShot(name: string, selector: string, size = { width: 1200, height: 700 }): Promise<App> {
  const app = await open(`./shot-${name}.tsx`, { platform: "macos", ...size });
  await app.waitFor(selector);
  return app;
}

/** Everything the screen shows, one text per line. */
export const allTexts = (app: App): string => app.texts().map(String).join("\n");

export { expect };
