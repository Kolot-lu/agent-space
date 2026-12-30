import { Text, View } from "nsh";
import { Tooltip } from "nsh/base";
import type { DevicePermission } from "../../generated";
import { Button } from "../../ui";
import type { UpdateStore } from "./store";

export type DeviceUpdateRowProps = {
  readonly deviceId: string;
  readonly store: UpdateStore;
  readonly permission: DevicePermission;
};

/** Update line of a device card: the daemon's version and an Update action. */
export function DeviceUpdateRow(props: DeviceUpdateRowProps) {
  const status = () => props.store.status();
  const canApply = () => props.permission === "full";
  const ready = () => {
    const current = status();
    return current != null && (current.phase === "ready" || current.phase === "draining");
  };
  const summary = (): string => {
    const current = status();
    if (current == null) {
      return "Update status unavailable";
    }
    switch (current.phase) {
      case "downloading":
        return `Downloading ${current.available ?? "update"}`;
      case "applying":
        return `Updating to ${current.available ?? "the new version"}`;
      case "draining":
        return `${current.waiting_for.length} agents are working. ${current.available ?? ""} installs when they finish.`;
      case "ready":
        return `Daemon ${current.current} · ${current.available ?? ""} ready`;
      default:
        if (!current.can_install) {
          return `Daemon ${current.current} · cannot update itself: ${current.cannot_install_reason ?? "updates are off"}`;
        }
        return `Daemon ${current.current} · up to date`;
    }
  };
  return (
    <View class="flex-row items-center gap-2 flex-wrap" testID={`device-update-row-${props.deviceId}`}>
      <Text testID={`device-update-text-${props.deviceId}`} class="flex-1 min-w-0 text-[12.5px] leading-[17px] text-muted-foreground">
        {summary()}
      </Text>
      <If when={ready() && status()?.phase === "ready"}>
        <View
          tooltip={
            canApply() ? undefined : (
              <Tooltip
                placement="top"
                class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[260px]"
              >
                <Text class="text-[12px] text-popover-foreground">
                  This device is view-only. Ask its owner for full control to update it.
                </Text>
              </Tooltip>
            )
          }
        >
          <Button
            label="Update"
            size="sm"
            variant="primary"
            testID={`device-update-${props.deviceId}`}
            disabled={!canApply() || props.store.busy() != null}
            busy={props.store.busy() === "apply"}
            onPress={() => {
              const version = status()?.available;
              if (version != null) {
                void props.store.apply(version, false);
              }
            }}
          />
        </View>
      </If>
      <If when={props.store.error()}>
        {(message) => (
          <Text testID={`device-update-error-${props.deviceId}`} class="basis-full text-[12px] leading-[16px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
    </View>
  );
}
