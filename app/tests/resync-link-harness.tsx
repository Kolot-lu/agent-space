import { mount, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { watchLink } from "../src/api";
import { createFakeDevice } from "../src/shell/devices/fake-device";

/**
 * Shows how often `watchLink` says "read again" for a client whose daemon can push a resync
 * event, which is what the Feed, the Workspace lists and the transcript key their reloads on.
 */
export function mountResyncLink(): void {
  function Harness() {
    const device = createFakeDevice({ answer: () => ({ type: "done" }) });
    device.client.start();
    queueMicrotask(() => device.welcome());
    const link = watchLink(() => device.client);
    return (
      <View class="flex-1 p-4 gap-2">
        <Text testID="returns">{`returns:${link.returns()}`}</Text>
        <View
          testID="push-resync"
          role="button"
          onPress={() => device.push({ type: "resync", missed: 9 })}
        >
          <Text>push resync</Text>
        </View>
        <View
          testID="push-other"
          role="button"
          onPress={() => device.push({ type: "session_slots_changed" })}
        >
          <Text>push other</Text>
        </View>
      </View>
    );
  }
  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
