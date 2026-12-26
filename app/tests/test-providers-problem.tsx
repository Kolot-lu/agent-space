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

function ProblemHarness() {
  const store = createProviderSetupStore();
  store.seed([SAMPLE_SETUP_STATUSES.problem!, SAMPLE_SETUP_STATUSES.not_installed!]);
  return (
    <ProvidersScreen
      store={store}
      gitSetup={sampleGitSetupStore()}
      catalog={SAMPLE_CATALOG_PROVIDERS}
      doctorReport={SAMPLE_DOCTOR_REPORT}
    />
  );
}

mount(() => (
  <Window id="main">
    <ProblemHarness />
  </Window>
));
