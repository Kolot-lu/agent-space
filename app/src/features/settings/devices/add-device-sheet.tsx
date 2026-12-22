import { Text, View } from "nsh";
import { AppDialog, Banner, Button, Chip, RadioCard, RadioCardGroup } from "../../../ui";
import { FieldError } from "../field-error";
import type { AddDeviceController } from "./add-device-controller";
import { Field } from "./field";
import { connectionLabel, permissionLabel, type ConnectMethod } from "./devices-model";
import { TransportFields } from "./transport-fields";

const METHODS: readonly {
  readonly id: ConnectMethod;
  readonly title: string;
  readonly text: string;
}[] = [
  {
    id: "p2p",
    title: "Pair with code (P2P)",
    text: "Default. Run kas pair on the device and enter the code. Works through NAT and firewalls.",
  },
  {
    id: "ssh",
    title: "SSH",
    text: "Use an SSH host you already reach with a key or an agent.",
  },
  {
    id: "vpn",
    title: "Same network / VPN",
    text: "Connect to a daemon on your LAN or a Tailscale / WireGuard network.",
  },
];

const STEPS = ["Method", "Connect", "Done"] as const;

function Steps(props: { readonly controller: AddDeviceController }) {
  const steps = () =>
    STEPS.map((label, index) => ({
      label,
      n: index + 1,
      current: props.controller.step() === index + 1,
    }));
  return (
    <View class="flex-row gap-1.5" accessibilityLabel="Steps">
      <Each of={steps()} key={(s) => `${s.n}-${s.current}`}>
        {(s) => (
          <Chip label={`${s().n} ${s().label}`} selected={s().current} testID={`add-device-step-${s().n}`} />
        )}
      </Each>
    </View>
  );
}

function MethodStep(props: { readonly controller: AddDeviceController }) {
  const c = props.controller;
  return (
    <View testID="add-device-methods" class="gap-2">
      <RadioCardGroup accessibilityLabel="Connection method">
        <Each of={METHODS} key={(m) => m.id}>
          {(method) => (
            <RadioCard
              testID={`add-device-method-${method().id}`}
              label={method().title}
              description={method().text}
              checked={c.draft().method === method().id}
              onSelect={() => c.pickMethod(method().id)}
            />
          )}
        </Each>
      </RadioCardGroup>
    </View>
  );
}

function DoneStep(props: { readonly controller: AddDeviceController }) {
  const c = props.controller;
  const device = () => c.added();
  return (
    <View testID="add-device-done" class="gap-3">
      <Banner tone="success" testID="add-device-paired">
        <Text class="text-[13px] text-foreground">
          {`Paired. ${device() == null ? "" : connectionLabel(device()!, undefined)} connection saved.`}
        </Text>
      </Banner>
      <Field
        label="Device name"
        testID="add-device-name"
        value={c.name()}
        class="w-full"
        onChange={c.setName}
      />
      <View class="gap-0.5" testID="add-device-permission">
        <Text class="text-[12px] leading-[16px] text-muted-foreground">Permission</Text>
        <Text class="text-[13px] text-foreground">
          {device() == null ? "" : `${permissionLabel(device()!.permission)} (set by the device)`}
        </Text>
      </View>
    </View>
  );
}

export type AddDeviceSheetProps = { readonly controller: AddDeviceController };

/** "Add device": method → connect → done. */
export function AddDeviceSheet(props: AddDeviceSheetProps) {
  const c = props.controller;
  const label = (first: string, second: string, third: string): string =>
    c.step() === 1 ? first : c.step() === 2 ? second : third;
  return (
    <AppDialog
      open={c.open()}
      animation="fade"
      role="dialog"
      accessibilityLabel="Add device"
      closeOnEscape={!c.busy()}
      closeOnBackdropPress={!c.busy()}
      onOpenChange={({ open }) => {
        if (!open) {
          c.close();
        }
      }}
      class="m-auto w-[620px] max-w-[94%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="add-device-sheet" class="gap-3 p-4">
        <View class="flex-row items-center gap-3">
          <Text class="flex-1 text-[15px] leading-[20px] font-semibold text-foreground">
            Add device
          </Text>
          <Steps controller={c} />
        </View>
        <If when={c.step() === 1}>
          <MethodStep controller={c} />
        </If>
        <If when={c.step() === 2}>
          <TransportFields
            draft={c.draft}
            edit={c.edit}
            showCode
            disabled={c.busy()}
            prefix="add-device"
          />
        </If>
        <If when={c.step() === 3}>
          <DoneStep controller={c} />
        </If>
        <FieldError testID="add-device-error" message={c.error()} />
        <View class="flex-row justify-end gap-2 pt-1">
          <If when={c.step() !== 3}>
            <Button
              label={label("Cancel", "Back", "")}
              testID="add-device-back"
              disabled={c.busy()}
              onPress={() => (c.step() === 1 ? c.close() : c.back())}
            />
          </If>
          <Button
            label={label("Continue", "Pair", "Done")}
            variant="primary"
            testID="add-device-next"
            busy={c.busy()}
            disabled={c.busy()}
            onPress={() => {
              void c.next();
            }}
          />
        </View>
      </View>
    </AppDialog>
  );
}
