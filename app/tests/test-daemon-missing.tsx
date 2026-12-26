import { sampleGitSetupStore } from "../src/features/providers";
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_FIRST_RUN_STATUSES, ProvidersScreen, createProviderSetupStore } from "../src/features/providers";
import { SAMPLE_CATALOG_PROVIDERS } from "../src/features/settings/sample-models";
import { installCommand } from "../src/api/daemon-binary";

/**
 * First-run screen when the daemon program was not found (no daemon).
 */
function DaemonMissingHarness() {
  const store = createProviderSetupStore();
  store.seed([...SAMPLE_FIRST_RUN_STATUSES]);
  return (
    <ProvidersScreen
      store={store}
      gitSetup={sampleGitSetupStore()}
      catalog={SAMPLE_CATALOG_PROVIDERS}
      daemonMissing={installCommand("macos")}
      onRetryDaemon={() => undefined}
      writeClipboard={async () => "written"}
    />
  );
}

mount(() => (
  <Window id="main">
    <DaemonMissingHarness />
  </Window>
));
