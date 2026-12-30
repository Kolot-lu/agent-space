import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import {
  SAMPLE_SETUP_STATUSES,
  createProviderSetupStore,
  sampleGitSetupStore,
} from "../src/features/providers";
import { AppSettingsShell } from "../src/features/settings";
import { SAMPLE_CATALOG_PROVIDERS } from "../src/features/settings/sample-models";
import type { AppSettingsSection } from "../src/features/settings";
import { createCommandsStore } from "../src/features/commands";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";

/**
 * Settings shell on the Providers / Diagnostics pages. Store actions are recorded
 * into a text line instead of reaching a daemon.
 */
function Harness() {
  const store = createProviderSetupStore();
  store.seed([
    SAMPLE_SETUP_STATUSES.ready!,
    { provider: "cursor", state: "needs_sign_in", found: [], version: "1.4.0" },
  ]);
  const last = signal("none");
  const record = (name: string) => async () => {
    last.set(name);
    return null;
  };
  store.update = record("update");
  store.switchAccount = record("switch");
  store.signOut = record("sign_out");
  store.reinstall = record("reinstall");
  store.remove = record("remove");
  const section = signal<AppSettingsSection>("providers");
  const client = createDaemonClient({
    token: "t",
    autoReconnect: false,
    createSocket: () => new FakeWebSocket({ autoOpen: true }) as unknown as WebSocket,
  });
  return (
    <View class="flex-1">
      <Text testID="last-action">{`last: ${last()}`}</Text>
      <AppSettingsShell
        client={client}
        commands={createCommandsStore()}
        section={section()}
        onSectionChange={section.set}
        providerSetup={store}
        gitSetup={sampleGitSetupStore()}
        catalog={SAMPLE_CATALOG_PROVIDERS}
        diagnostics={{ report: SAMPLE_DOCTOR_REPORT }}
        writeClipboard={async () => "written"}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
