import { Text, View, effect, signal, untracked } from "nsh";
import { mountInWindow } from "./harness-mount";
import { createDaemonClient } from "../../api";
import { FakeWebSocket } from "../../api/fake-socket";
import type { DeviceRecord, DeviceStatus } from "../../generated";
import { DEVICE_HOME, DEVICE_OLD, DEVICE_VPS, NOW, STATUSES } from "../settings/devices/devices-fixtures";
import { DeviceCard } from "../settings/devices/device-card";
import { createUpdateFake } from "./fake-daemon";
import { READY, sampleStatus } from "./fixtures";
import { DeviceUpdateNote } from "./device-note";
import { createMismatchController } from "./mismatch";
import { MismatchBanner } from "./mismatch-banner";
import { createUpdateStore } from "./store";

export type PartsView =
  | "mismatch-older"
  | "mismatch-newer"
  | "device-full"
  | "device-view-only"
  | "device-offline"
  | "note-ready"
  | "note-dev-build"
  | "device-incompatible"
  | "device-incompatible-relayed";

const OLDER = 1;
const NEWER = 9;

/** A client whose daemon rejected the hello and talks the maintenance protocol. */
function mismatchedClient(serverProtocol: number) {
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "t",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  socket.send = (text: string) => {
    const message = JSON.parse(text) as { type?: string; maintenance?: string };
    if (message.type === "hello") {
      queueMicrotask(() => {
        socket.simulateMessage(
          JSON.stringify({ type: "rejected", error: { code: "version_mismatch", message: "protocol differs" } }),
        );
        socket.simulateMessage(
          JSON.stringify({
            maintenance_hello: { server_protocol: serverProtocol, daemon_version: "0.7.4", build_id: "sample" },
          }),
        );
      });
    } else if (message.maintenance != null) {
      queueMicrotask(() =>
        socket.simulateMessage(
          JSON.stringify({
            maintenance_status: {
              daemon_version: "0.7.4",
              phase: "ready",
              available: "0.8.0",
              can_install: true,
              reason: null,
            },
          }),
        ),
      );
    }
  };
  return client;
}

const DEVICE: Record<string, { record: DeviceRecord; status: DeviceStatus }> = {
  "device-full": { record: DEVICE_VPS, status: STATUSES["dev-build"]! },
  "device-view-only": { record: { ...DEVICE_HOME, last_seen: NOW - 60_000 }, status: STATUSES["dev-build"]! },
  "note-ready": { record: DEVICE_VPS, status: STATUSES["dev-build"]! },
  "note-dev-build": { record: DEVICE_VPS, status: STATUSES["dev-build"]! },
  "device-offline": {
    record: DEVICE_HOME,
    status: { state: "offline", since: NOW - 60_000, error: "ssh: connect to host home: Connection refused" },
  },
  "device-incompatible": { record: DEVICE_OLD, status: STATUSES["dev-old"]! },
  "device-incompatible-relayed": { record: DEVICE_OLD, status: STATUSES["dev-old"]! },
};

/** Mounts the mismatch banner or a device card with its update row. */
export function mountPartsHarness(view: PartsView): void {
  function Harness() {
    const ready = signal(false);
    const mismatch = createMismatchController({ appProtocol: 5, updateApp: async () => undefined });
    const fake = createUpdateFake(
      view === "note-dev-build"
        ? sampleStatus({
            current: "0.0.0",
            can_install: false,
            cannot_install: "dev_build",
            cannot_install_reason: "this is a development build from source; it does not update itself",
          })
        : READY,
    );
    const store = createUpdateStore();
    effect(() => {
      if (!fake.ready() || ready()) {
        return;
      }
      untracked(() => {
        ready.set(true);
        store.bind(fake.client);
        if (view.startsWith("mismatch") || view === "device-incompatible-relayed") {
          const client = mismatchedClient(view === "mismatch-newer" ? NEWER : OLDER);
          client.start();
          void mismatch.begin(client);
        }
      });
    });
    const device = DEVICE[view];
    return (
      <View testID="updates-harness" class="flex-1 bg-background">
        <Text testID="updates-harness-log" class="absolute h-px w-px opacity-0">
          {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
        </Text>
        <MismatchBanner controller={mismatch} />
        <If when={view.startsWith("note-") && ready()}>
          <DeviceUpdateNote
            deviceId={DEVICE_VPS.id}
            name={DEVICE_VPS.name}
            store={store}
            permission="full"
            platform="darwin"
          />
        </If>
        <If when={device != null && ready()}>
          <View class="p-6 flex-row">
            <DeviceCard
              device={device!.record}
              status={device!.status}
              nowMs={NOW}
              error={null}
              updateStore={view.startsWith("device-incompatible") ? null : store}
              mismatch={view === "device-incompatible-relayed" ? mismatch : undefined}
              onRename={async () => true}
              onReconnect={() => undefined}
              onChange={() => undefined}
              onRemove={() => undefined}
            />
          </View>
        </If>
      </View>
    );
  }
  mountInWindow(Harness);
}
