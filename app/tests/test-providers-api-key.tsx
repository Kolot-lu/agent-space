import { sampleGitSetupStore } from "../src/features/providers";
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import {
  ProvidersScreen,
  SAMPLE_SETUP_STATUSES,
  createProviderSetupStore,
} from "../src/features/providers";
import { SAMPLE_CATALOG_PROVIDERS } from "../src/features/settings/sample-models";

/**
 * Needs sign-in card; Save key fails with a fake error for inline FieldError.
 */
function ApiKeyHarness() {
  const store = createProviderSetupStore();
  store.seed([SAMPLE_SETUP_STATUSES.needs_sign_in!, SAMPLE_SETUP_STATUSES.not_installed!]);
  store.setApiKey = async () => {
    store.actionError.set({ ...store.actionError(), claude: "Key rejected by the daemon." });
    store.busy.set({ ...store.busy(), claude: undefined });
    return null;
  };
  return (
    <ProvidersScreen
      store={store}
      gitSetup={sampleGitSetupStore()}
      catalog={SAMPLE_CATALOG_PROVIDERS}
      doctorReport={SAMPLE_DOCTOR_REPORT}
      writeClipboard={async () => "written"}
    />
  );
}

mount(() => (
  <Window id="main">
    <ApiKeyHarness />
  </Window>
));
