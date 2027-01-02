import { Text, View } from "nsh";
import { installCommand } from "../../api/daemon-binary";
import type { DevicePermission, UpdateStatus } from "../../generated";
import { Banner, Button } from "../../ui";
import type { UpdateStore } from "./store";

/** What the strip for one remote device says, from the device's own update status. */
export type DeviceNoteView =
  | { readonly kind: "hidden" }
  | { readonly kind: "ready"; readonly text: string; readonly version: string }
  | { readonly kind: "progress"; readonly text: string }
  | { readonly kind: "cannot"; readonly text: string; readonly command: string | null };

/** Pure view of `status`; null (not asked yet) shows nothing, so the strip never contradicts the card. */
export function deviceNoteView(name: string, status: UpdateStatus | null, platform: string): DeviceNoteView {
  if (status == null) {
    return { kind: "hidden" };
  }
  switch (status.phase) {
    case "downloading":
      return { kind: "progress", text: `Downloading ${status.available ?? "the update"} on ${name}` };
    case "applying":
      return { kind: "progress", text: `Updating ${name} to ${status.available ?? "the new version"}` };
    case "draining":
      return {
        kind: "progress",
        text: `${name} updates to ${status.available ?? "the new version"} when its agents finish`,
      };
    default:
      break;
  }
  if (!status.can_install) {
    return { kind: "cannot", ...cannotView(name, status, platform) };
  }
  if (status.phase === "ready" && status.available != null) {
    return { kind: "ready", text: `Update available on ${name}: ${status.available}`, version: status.available };
  }
  return { kind: "hidden" };
}

/** The words and the command for a daemon that cannot update itself, chosen by its typed reason. */
function cannotView(
  name: string,
  status: UpdateStatus,
  platform: string,
): { readonly text: string; readonly command: string | null } {
  const reason = status.cannot_install_reason ?? "updates are off";
  switch (status.cannot_install) {
    case "dev_build":
      return {
        text: `${name} runs ${status.current}, a development build. It cannot update itself. Install a release on it:`,
        command: installCommand(platform),
      };
    case "disabled":
      // Updates are switched off on purpose: a release install would not help.
      return { text: `${name} does not update itself: ${reason}.`, command: null };
    case "read_only":
      return {
        text: `${name} cannot update itself: ${reason}. Update it with its package manager, or install a release:`,
        command: installCommand(platform),
      };
    default:
      // "other", or a daemon too old to say why.
      return {
        text: `${name} cannot update itself: ${reason}. Run kas update on it, or install a release:`,
        command: installCommand(platform),
      };
  }
}

export type DeviceUpdateNoteProps = {
  readonly deviceId: string;
  readonly name: string;
  readonly store: UpdateStore | null;
  readonly permission: DevicePermission | null;
  /** Platform of the machine that shows the command (picks the install script). */
  readonly platform?: string;
};

/** "Update available on <device>" with an Update button, or why the device cannot update itself. */
export function DeviceUpdateNote(props: DeviceUpdateNoteProps) {
  const view = (): DeviceNoteView =>
    props.store == null
      ? { kind: "hidden" }
      : deviceNoteView(props.name, props.store.status(), props.platform ?? process.platform);
  return (
    <Each of={view().kind === "hidden" ? [] : [view()]} key={(v: DeviceNoteView) => v.kind}>
      {() => (
        <Banner
          tone="info"
          testID={`device-update-banner-${props.deviceId}`}
          actions={
            <If when={view().kind === "ready"}>
              <Button
                label="Update"
                size="sm"
                testID={`device-update-banner-apply-${props.deviceId}`}
                disabled={props.permission !== "full" || props.store?.busy() != null}
                busy={props.store?.busy() === "apply"}
                onPress={() => {
                  const value = view();
                  if (value.kind === "ready") {
                    void props.store?.apply(value.version, false);
                  }
                }}
              />
            </If>
          }
        >
          <View class="gap-1">
            <Text class="text-[13px] text-foreground">{view().kind === "hidden" ? "" : (view() as { text: string }).text}</Text>
            <If when={view().kind === "cannot" && (view() as { command: string | null }).command != null}>
              <Text
                class="font-mono text-[12px] text-muted-foreground"
                testID={`device-update-banner-command-${props.deviceId}`}
              >
                {(view() as { command: string | null }).command ?? ""}
              </Text>
            </If>
          </View>
        </Banner>
      )}
    </Each>
  );
}
