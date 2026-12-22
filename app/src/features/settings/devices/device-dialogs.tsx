import { Text, View } from "nsh";
import { signal } from "nsh";
import type { DeviceRecord, Transport } from "../../../generated";
import { AppDialog, Button, Checkbox, SegmentedControl } from "../../../ui";
import { FieldError } from "../field-error";
import {
  buildFromDraft,
  draftFromTransport,
  type ConnectMethod,
  type TransportDraft,
} from "./devices-model";
import { TransportFields } from "./transport-fields";

const CARD =
  "m-auto w-[480px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm";

export type RemoveDeviceDialogProps = {
  readonly device: DeviceRecord;
  readonly busy: boolean;
  readonly error: string | null;
  readonly onCancel: () => void;
  readonly onConfirm: (revokeRemote: boolean) => void;
};

/** Confirms removing a device; "also revoke on the device" is on by default. */
export function RemoveDeviceDialog(props: RemoveDeviceDialogProps) {
  const revoke = signal(true);
  return (
    <AppDialog
      open
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Remove device"
      onOpenChange={({ open }) => {
        if (!open && !props.busy) {
          props.onCancel();
        }
      }}
      class={CARD}
    >
      <View testID="remove-device-dialog" class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          {`Remove “${props.device.name}”?`}
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          Agents on that device keep working. This app stops showing it and forgets how to reach it.
        </Text>
        <Checkbox
          testID="remove-device-revoke"
          checked={revoke()}
          onChange={revoke.set}
          accessibilityLabel="Also revoke on the device"
        >
          <Text class="text-[13px] text-foreground">
            Also revoke this computer's access on the device
          </Text>
        </Checkbox>
        <FieldError testID="remove-device-error" message={props.error} />
        <View class="flex-row justify-end gap-2 pt-1">
          <Button label="Cancel" testID="remove-device-cancel" disabled={props.busy} onPress={props.onCancel} />
          <Button
            label="Remove device"
            variant="danger"
            testID="remove-device-confirm"
            busy={props.busy}
            disabled={props.busy}
            onPress={() => props.onConfirm(revoke())}
          />
        </View>
      </View>
    </AppDialog>
  );
}

export type ChangeConnectionDialogProps = {
  readonly device: DeviceRecord;
  readonly busy: boolean;
  readonly error: string | null;
  readonly onCancel: () => void;
  readonly onSave: (transport: Transport) => void;
};

const METHOD_OPTIONS = [
  { value: "p2p", label: "P2P" },
  { value: "ssh", label: "SSH" },
  { value: "vpn", label: "Network / VPN" },
] as const;

/** Edits how a device is reached (`SetTransport`). */
export function ChangeConnectionDialog(props: ChangeConnectionDialogProps) {
  const draft = signal<TransportDraft>(draftFromTransport(props.device.transport));
  const problem = signal<string | null>(null);
  const save = (): void => {
    const built = buildFromDraft(draft(), false);
    if (!built.ok) {
      problem.set(built.error);
      return;
    }
    problem.set(null);
    props.onSave(built.transport);
  };
  const close = props.onCancel;
  return (
    <AppDialog
      open
      animation="fade"
      role="dialog"
      accessibilityLabel="Change connection"
      onOpenChange={({ open }) => {
        if (!open && !props.busy) {
          close();
        }
      }}
      class={CARD}
    >
      <View testID="change-connection-dialog" class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          {`Change connection · ${props.device.name}`}
        </Text>
        <SegmentedControl<ConnectMethod>
          options={METHOD_OPTIONS}
          value={draft().method}
          accessibilityLabel="Connection method"
          testID="change-connection-method"
          onChange={(method) => draft.set({ ...draft(), method })}
        />
        <TransportFields
          draft={draft}
          edit={(patch) => draft.set({ ...draft(), ...patch })}
          showCode={false}
          disabled={props.busy}
          prefix="change-connection"
        />
        <FieldError testID="change-connection-error" message={problem() ?? props.error} />
        <View class="flex-row justify-end gap-2 pt-1">
          <Button label="Cancel" testID="change-connection-cancel" disabled={props.busy} onPress={close} />
          <Button
            label="Save"
            variant="primary"
            testID="change-connection-save"
            busy={props.busy}
            disabled={props.busy}
            onPress={save}
          />
        </View>
      </View>
    </AppDialog>
  );
}
