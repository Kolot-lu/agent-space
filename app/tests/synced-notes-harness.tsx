import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { createFakeSidecar } from "../src/api";
import { SyncedNotes } from "../src/shell/devices/device-banners";
import { createDeviceSession } from "../src/shell/devices/device-session";
import { createFakeDevice } from "../src/shell/devices/fake-device";
import { VPS } from "../src/shell/devices/fixtures";
import { Button } from "../src/ui";

function Harness() {
  const sidecar = createFakeSidecar({
    devices: [VPS],
    statuses: { [VPS.id]: { state: "online", path: "ssh", rtt_ms: 38 } },
  });
  const devices = createDeviceSession({
    localName: "This computer",
    localClient: () => null,
    localVersion: () => null,
    connect: async () => ({ sidecar, token: "t" }),
    createClient: (device) =>
      createFakeDevice({ device: device.id, answer: () => ({ type: "done" }) }).client,
  });
  const note = (id: string, name: string, events: number, needsYou: number) => ({
    device: id,
    deviceName: name,
    events,
    needsYou,
  });
  void devices.start().then(() =>
    devices.notes.set([note(VPS.id, "vps", 1, 0), note("elsewhere", "laptop", 0, 1)]),
  );
  return (
    <View class="flex-1 bg-background p-2 gap-2">
      <Button
        label="Lose the link"
        testID="lose-link"
        onPress={() =>
          sidecar.emit({
            type: "device_status_changed",
            device: VPS.id,
            status: { state: "connecting" },
          })
        }
      />
      <SyncedNotes notes={devices.notes()} onDismiss={devices.dismissNote} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
