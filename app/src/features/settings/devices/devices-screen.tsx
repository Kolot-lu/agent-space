import { Scroll, Text, View, cleanup, signal, type JSX } from "nsh";
import {
  connectSidecar,
  deviceOps,
  errorMessage,
  remoteAccess,
  type RemoteAccessApi,
  type SidecarClient,
} from "../../../api";
import type { DaemonClient } from "../../../api";
import type { DeviceRecord } from "../../../generated";
import { Banner, Button, EmptyState, LoadingIndicator, loadWhen } from "../../../ui";
import { createAccessController } from "./access-controller";
import { createAddDeviceController } from "./add-device-controller";
import { AddDeviceSheet } from "./add-device-sheet";
import { DeviceCard } from "./device-card";
import { ChangeConnectionDialog, RemoveDeviceDialog } from "./device-dialogs";
import { createDevicesController, type DevicesController } from "./devices-controller";
import { ThisDevice } from "./this-device";
import type { UpdateHub } from "../../updates";

export type DevicesSettingsProps = {
  /** The local daemon: "This device" talks to it. */
  readonly client: DaemonClient;
  /** Injected for tests and screenshots; otherwise started on demand. */
  readonly sidecar?: SidecarClient;
  readonly access?: RemoteAccessApi;
  readonly connect?: () => Promise<SidecarClient>;
  /** Frozen clock for tests and screenshots. */
  readonly nowMs?: number;
  /** Combined "needs you" list of all devices, shown under the cards. */
  readonly extra?: JSX.Element;
  /** Update stores, with the client of each remote device, for the update row of its card. */
  readonly updateHub?: UpdateHub;
  readonly clientOfDevice?: (deviceId: string) => DaemonClient | null;
  /** The device list changed here: the rest of the app reads it again. */
  readonly onDevicesChanged?: () => void;
};

function DevicesBody(props: {
  readonly sidecar: SidecarClient;
  readonly access: RemoteAccessApi;
  readonly nowMs?: number;
  readonly extra?: JSX.Element;
  readonly updateHub?: UpdateHub;
  readonly clientOfDevice?: (deviceId: string) => DaemonClient | null;
  readonly onDevicesChanged?: () => void;
}) {
  const ops = deviceOps(props.sidecar);
  const devices: DevicesController = createDevicesController(props.sidecar, ops, () =>
    props.onDevicesChanged?.(),
  );
  const add = createAddDeviceController(ops, {
    onAdded: devices.added,
    onRenamed: devices.renamed,
  });
  const access = createAccessController(props.access, props.nowMs);
  const removing = signal<DeviceRecord | null>(null);
  const changing = signal<DeviceRecord | null>(null);
  const busy = signal(false);
  const now = (): number => props.nowMs ?? Date.now();
  const failure = (id: string | undefined): string | null =>
    devices.actionError()?.device === id ? devices.actionError()!.message : null;
  const run = async (work: () => Promise<boolean>, close: () => void): Promise<void> => {
    busy.set(true);
    try {
      if (await work()) {
        close();
      }
    } finally {
      busy.set(false);
    }
  };
  return (
    <View testID="devices-body" class="w-full max-w-[1040px] gap-4">
      <View class="flex-row items-center gap-3">
        <View class="flex-1 gap-1">
          <Text class="text-[20px] leading-[26px] font-semibold text-foreground">Devices</Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            Machines running the Kolot Agent Space daemon. Each project lives on one device; this app
            controls them all.
          </Text>
        </View>
        <Button label="Add device" icon="plus" variant="primary" testID="devices-add" onPress={add.show} />
      </View>
      <If when={!devices.linkUp()}>
        <Banner tone="warn" testID="devices-link-down">
          <Text class="text-[13px] text-foreground">
            Lost the connection to the device service. Reconnecting…
          </Text>
        </Banner>
      </If>
      <If when={devices.error()}>
        {(message) => (
          <EmptyState testID="devices-load-error" title="Could not load devices" description={message()} />
        )}
      </If>
      <If when={devices.loading() && devices.devices().length === 0 && devices.error() == null}>
        <LoadingIndicator label="Loading devices" />
      </If>
      <If
        when={devices.devices().length > 0}
        else={
          <If when={!devices.loading() && devices.error() == null}>
            <EmptyState
              testID="devices-empty"
              title="No remote devices yet"
              description="Add a VPS or another computer to run agents there and control them from here."
              action={<Button label="Add device" variant="primary" testID="devices-empty-add" onPress={add.show} />}
            />
          </If>
        }
      >
        <View testID="devices-grid" class="flex-row flex-wrap gap-3">
          <Each of={devices.devices()} key={(d) => d.id}>
            {(device) => {
              const updateStore = props.updateHub?.of(device().id, props.clientOfDevice?.(device().id) ?? null) ?? null;
              loadWhen(() => updateStore, (store) => store.refreshIfStale());
              return (
                <DeviceCard
                  device={device()}
                  status={devices.statuses()[device().id]}
                  nowMs={now()}
                  error={failure(device().id)}
                  updateStore={updateStore}
                  mismatch={props.updateHub?.mismatches.of(device().id)}
                  onRename={(name) => devices.rename(device().id, name)}
                  onReconnect={() => {
                    void devices.reconnect(device().id);
                  }}
                  onChange={() => changing.set(device())}
                  onRemove={() => removing.set(device())}
                />
              );
            }}
          </Each>
        </View>
      </If>
      {props.extra}
      <ThisDevice access={access} />
      <AddDeviceSheet controller={add} />
      <If when={removing()}>
        {(device) => (
          <RemoveDeviceDialog
            device={device()}
            busy={busy()}
            error={failure(device().id)}
            onCancel={() => removing.set(null)}
            onConfirm={(revoke) =>
              void run(() => devices.remove(device().id, revoke), () => removing.set(null))
            }
          />
        )}
      </If>
      <If when={changing()}>
        {(device) => (
          <ChangeConnectionDialog
            device={device()}
            busy={busy()}
            error={failure(device().id)}
            onCancel={() => changing.set(null)}
            onSave={(transport) =>
              void run(() => devices.setTransport(device().id, transport), () => changing.set(null))
            }
          />
        )}
      </If>
    </View>
  );
}

/** App Settings → Devices. Starts the `kas connect` sidecar only when it opens. */
export function DevicesSettings(props: DevicesSettingsProps) {
  const sidecar = signal<SidecarClient | null>(props.sidecar ?? null);
  const startError = signal<string | null>(null);
  const attempt = (): void => {
    startError.set(null);
    (props.connect ?? connectSidecar)().then(
      (client) => {
        sidecar.set(client);
      },
      (caught) => startError.set(errorMessage(caught)),
    );
  };
  if (props.sidecar == null) {
    attempt();
    cleanup(() => sidecar()?.stop());
  }
  return (
    <View testID="devices-screen" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-5">
        <If when={sidecar()}>
          {(client) => (
            <DevicesBody
              sidecar={client()}
              access={props.access ?? remoteAccess(props.client)}
              nowMs={props.nowMs}
              extra={props.extra}
              updateHub={props.updateHub}
              clientOfDevice={props.clientOfDevice}
              onDevicesChanged={props.onDevicesChanged}
            />
          )}
        </If>
        <If when={sidecar() == null && startError() == null}>
          <LoadingIndicator label="Starting the device service" />
        </If>
        <If when={startError()}>
          {(message) => (
            <EmptyState
              testID="devices-start-error"
              title="The device service did not start"
              description={message()}
              action={<Button label="Try again" testID="devices-start-retry" onPress={attempt} />}
            />
          )}
        </If>
      </Scroll>
    </View>
  );
}
