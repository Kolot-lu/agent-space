import { Text, View } from "nsh";
import { Banner, Button, Chip, Panel, Switch, loadWhen } from "../../../ui";
import { SettingsPage } from "../settings-page";
import { createNotifyEventsController } from "./controller";
import { EVENT_ROWS, permissionNote, type NotifySettingsHost } from "./model";

export type NotificationsSettingsProps = {
  readonly host: NotifySettingsHost;
};

/** Settings › Notifications: OS switch per device (this laptop) and event switches (per daemon). */
export function NotificationsSettings(props: NotificationsSettingsProps) {
  const host = props.host;
  const controller = createNotifyEventsController(host);

  loadWhen(
    () => host.eventsDevice(),
    () => controller.reload(),
  );

  // The system may have been changed since the app last looked.
  loadWhen(
    () => true,
    () => host.refreshPermission(),
  );

  const denied = () => host.permission() === "denied";
  const note = () => permissionNote(host.permission());

  return (
    <SettingsPage
      testID="notifications-settings"
      title="Notifications"
      titleTestID="notifications-title"
      subtitle="Where each device reports when you are away from this app."
    >
      <View class="gap-2">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          Channels per device
        </Text>
        <Panel testID="notify-channels" class="px-4 py-3 gap-3">
          <View class="flex-row items-center gap-4">
            <View class="flex-1 min-w-0 gap-0.5">
              <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
                OS notifications
              </Text>
              <Text class="text-[12px] leading-[16px] text-muted-foreground">
                Banner and sound on this computer, for every device
              </Text>
            </View>
            <Each of={host.devices()} key={(device) => device.id}>
              {(device) => (
                <View class="w-[120px] items-start gap-1">
                  <Text
                    class="text-[12px] leading-[16px] text-muted-foreground"
                    testID={`notify-device-${device().id}`}
                  >
                    {device().name}
                  </Text>
                  <Switch
                    checked={host.osOn(device().id)}
                    disabled={denied()}
                    accessibilityLabel={`OS notifications for ${device().name}`}
                    testID={`notify-os-${device().id}`}
                    onChange={(next) => {
                      host.setOsOn(device().id, next);
                      if (next && host.permission() === "default") {
                        void host.requestPermission();
                      }
                    }}
                  />
                </View>
              )}
            </Each>
          </View>
          <If when={note() != null}>
            <View class="flex-row items-center gap-3">
              <Text
                testID="notify-permission-note"
                class="flex-1 text-[12px] leading-[16px] text-muted-foreground"
              >
                {() => note() ?? ""}
              </Text>
              <If when={host.permission() === "default"}>
                <Button
                  label="Turn on notifications"
                  size="sm"
                  testID="notify-permission-request"
                  onPress={() => {
                    void host.requestPermission();
                  }}
                />
              </If>
            </View>
          </If>
        </Panel>
      </View>

      <View class="gap-2">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">Events</Text>
        <Text testID="notify-events-device" class="text-[12px] leading-[16px] text-muted-foreground">
          {() => `Stored on ${host.eventsDevice().name}`}
        </Text>
        <If when={controller.error() != null}>
          <Banner tone="fail" testID="notify-error" class="rounded-(--radius) border border-s-fail/40">
            <Text class="text-[13px] leading-[18px] text-foreground">
              {() => controller.error() ?? ""}
            </Text>
          </Banner>
        </If>
        <Panel testID="notify-events" class="overflow-hidden">
          <Each of={EVENT_ROWS} key={(row) => row.title}>
            {(row) => (
              <View class="flex-row items-center gap-4 px-4 py-2.5 border-b border-border">
                <View class="flex-1 min-w-0 gap-0.5">
                  <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
                    {row().title}
                  </Text>
                  <Text class="text-[12px] leading-[16px] text-muted-foreground">
                    {row().help}
                  </Text>
                </View>
                <Chip label="OS" />
                <Switch
                  checked={
                    row().kind == null ? host.offlineOn() : controller.isOn(row().kind!)
                  }
                  accessibilityLabel={`Notify on ${row().title}`}
                  testID={`notify-event-${row().kind ?? "device_offline"}`}
                  onChange={(next) => {
                    const kind = row().kind;
                    if (kind == null) {
                      host.setOfflineOn(next);
                    } else {
                      void controller.set(kind, next);
                    }
                  }}
                />
              </View>
            )}
          </Each>
        </Panel>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          Notifications never contain secret values or code; they link back to the item.
        </Text>
      </View>
    </SettingsPage>
  );
}
