import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { ProjectsScreen } from "../src/features/projects";
import { projectDeviceList } from "../src/shell/project-devices";
import { LOCAL_DEVICE, type DeviceEntry } from "../src/shell/devices/model";

const entry = (id: string, name: string, local: boolean): DeviceEntry => ({
  id,
  name,
  local,
  state: "online",
  path: null,
  rttMs: null,
  offlineSince: null,
  lastSeen: null,
  daemonVersion: null,
  updateAvailable: false,
});

/** New project sheet opened while a device this computer may only look at is preselected. */
function Harness() {
  const target = signal("vps");
  const devices = projectDeviceList(
    [entry(LOCAL_DEVICE, "This computer", true), entry("vps", "vps", false)],
    (id) => (id === "vps" ? "view_only" : null),
  );
  return (
    <View class="flex-1 bg-background">
      <Text testID="target-device">{`target ${target()}`}</Text>
      <ProjectsScreen
        projects={[]}
        devices={devices}
        targetDevice={target()}
        onTargetDeviceChange={target.set}
        openCreate
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
