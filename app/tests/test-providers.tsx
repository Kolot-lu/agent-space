import { sampleGitSetupStore } from "../src/features/providers";
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import {
  ProvidersScreen,
  SAMPLE_FIRST_RUN_STATUSES,
  createProviderSetupStore,
} from "../src/features/providers";
import { SAMPLE_CATALOG_PROVIDERS } from "../src/features/settings/sample-models";

/**
 * First-run providers screen with seeded statuses (no daemon).
 */
function ProvidersHarness() {
  const store = createProviderSetupStore();
  store.seed([...SAMPLE_FIRST_RUN_STATUSES]);
  return (
    <ProvidersScreen
      store={store}
      gitSetup={sampleGitSetupStore()}
      catalog={SAMPLE_CATALOG_PROVIDERS}
      doctorReport={SAMPLE_DOCTOR_REPORT}
      onContinue={() => undefined}
      onManage={() => undefined}
      writeClipboard={async () => "written"}
    />
  );
}

mount(() => (
  <Window id="main">
    <ProvidersHarness />
  </Window>
));
