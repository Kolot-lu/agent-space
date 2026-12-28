import { Text, View } from "nsh";
import { signal } from "nsh";
import type { DeviceRecord, DeviceStatus } from "../../../generated";
import { Button, Chip, Icon, Panel, StatusPill, TextInput } from "../../../ui";
import { DeviceUpdateRow, RemoteMismatchActions, type MismatchController, type UpdateStore } from "../../updates";
import {
  connectionLabel,
  permissionLabel,
  statusView,
  transportSummary,
} from "./devices-model";

export type DeviceCardProps = {
  readonly device: DeviceRecord;
  readonly status: DeviceStatus | undefined;
  readonly nowMs: number;
  readonly error: string | null;
  /** Update status of this device's daemon, when its connection is open. */
  readonly updateStore?: UpdateStore | null;
  /** Version-mismatch flow of this device (maintenance session through the sidecar). */
  readonly mismatch?: MismatchController;
  readonly onRename: (name: string) => Promise<boolean>;
  readonly onReconnect: () => void;
  readonly onChange: () => void;
  readonly onRemove: () => void;
};

function RenameRow(props: {
  readonly name: string;
  readonly id: string;
  readonly onSave: (name: string) => Promise<boolean>;
  readonly onDone: () => void;
}) {
  const text = signal(props.name);
  const save = async (): Promise<void> => {
    const next = text().trim();
    if (next === "" || next === props.name || (await props.onSave(next))) {
      props.onDone();
    }
  };
  return (
    <View class="flex-row items-center gap-1.5 flex-1 min-w-0">
      <TextInput
        testID={`device-rename-input-${props.id}`}
        accessibilityLabel="Device name"
        value={text()}
        class="flex-1"
        onChange={text.set}
        onSubmit={() => {
          void save();
        }}
      />
      <Button
        label="Save"
        size="sm"
        variant="primary"
        testID={`device-rename-save-${props.id}`}
        onPress={() => {
          void save();
        }}
      />
      <Button label="Cancel" size="sm" testID={`device-rename-cancel-${props.id}`} onPress={props.onDone} />
    </View>
  );
}

/** One device: name, live status, connection, permission and actions. */
export function DeviceCard(props: DeviceCardProps) {
  const renaming = signal(false);
  const view = () => statusView(props.status, props.device.last_seen, props.nowMs);
  const id = props.device.id;
  return (
    <Panel testID={`device-card-${id}`} class="flex-1 min-w-[290px] max-w-[440px] p-3.5 gap-3">
      <View class="flex-row items-center gap-2.5">
        <View class="size-[34px] items-center justify-center rounded-lg bg-surface-3">
          <Icon name="cpu" size={16} color="fg-2" decorative />
        </View>
        <If
          when={!renaming()}
          else={
            <RenameRow
              id={id}
              name={props.device.name}
              onSave={props.onRename}
              onDone={() => renaming.set(false)}
            />
          }
        >
          <Text
            testID={`device-name-${id}`}
            class="flex-1 min-w-0 text-[14px] leading-[18px] font-semibold text-foreground"
          >
            {props.device.name}
          </Text>
          <StatusPill testID={`device-status-${id}`} kind={view().kind} label={view().label} />
        </If>
      </View>
      <View class="flex-row flex-wrap gap-1.5">
        <Chip
          testID={`device-connection-${id}`}
          icon="activity"
          label={connectionLabel(props.device, props.status)}
        />
        <If when={view().latency}>
          {(latency) => <Chip testID={`device-latency-${id}`} mono label={latency()} />}
        </If>
        <Chip
          testID={`device-permission-${id}`}
          icon={props.device.permission === "full" ? "key" : "eye"}
          label={permissionLabel(props.device.permission)}
        />
      </View>
      <Text testID={`device-address-${id}`} class="text-[12px] leading-[16px] text-fg-3">
        {transportSummary(props.device.transport)}
      </Text>
      <If when={view().detail != null}>
        <Text testID={`device-detail-${id}`} class="text-[12.5px] leading-[17px] text-muted-foreground">
          {view().detail ?? ""}
        </Text>
      </If>
      <If when={props.status?.state === "incompatible"}>
        <RemoteMismatchActions deviceId={id} controller={props.mismatch} />
      </If>
      {/* Only a connected device can say anything about its updates; else the reason above is all. */}
      <If when={props.status?.state === "online" ? props.updateStore : null}>
        {(store) => (
          <DeviceUpdateRow deviceId={id} store={store()} permission={props.device.permission} />
        )}
      </If>
      <If when={props.error != null}>
        <Text testID={`device-error-${id}`} class="text-[12px] leading-[16px] text-destructive">
          {props.error ?? ""}
        </Text>
      </If>
      <View class="flex-row flex-wrap items-center gap-1.5 border-t border-border pt-2.5">
        <Button
          label="Reconnect"
          icon="refresh"
          size="sm"
          testID={`device-reconnect-${id}`}
          onPress={props.onReconnect}
        />
        <Button label="Rename" size="sm" testID={`device-rename-${id}`} onPress={() => renaming.set(true)} />
        <Button label="Change connection" size="sm" testID={`device-change-${id}`} onPress={props.onChange} />
        <View class="flex-1" />
        <Button
          label="Remove"
          size="sm"
          variant="dangerOutline"
          testID={`device-remove-${id}`}
          onPress={props.onRemove}
        />
      </View>
    </Panel>
  );
}
