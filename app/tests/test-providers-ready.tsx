import { sampleGitSetupStore } from "../src/features/providers";
import { mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import {
  ProvidersScreen,
  SAMPLE_SETUP_STATUSES,
  createProviderSetupStore,
} from "../src/features/providers";
import { SAMPLE_CATALOG_PROVIDERS } from "../src/features/settings/sample-models";

function ReadyHarness() {
  const store = createProviderSetupStore();
  store.seed([
    SAMPLE_SETUP_STATUSES.ready!,
    {
      ...SAMPLE_SETUP_STATUSES.ready!,
      provider: "cursor",
      account: { email: "u@cursor.dev", plan: "Pro" },
    },
  ]);
  const continued = signal(false);
  return (
    <>
      <ProvidersScreen
        store={store}
        gitSetup={sampleGitSetupStore()}
        catalog={SAMPLE_CATALOG_PROVIDERS}
        doctorReport={SAMPLE_DOCTOR_REPORT}
        onContinue={() => continued.set(true)}
      />
      <If when={continued()}>
        <Window id="continued-flag">
          <></>
        </Window>
      </If>
    </>
  );
}

mount(() => (
  <Window id="main">
    <ReadyHarness />
  </Window>
));
