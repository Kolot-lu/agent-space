import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { DoctorScreen, SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import { SAMPLE_PROVIDERS } from "../src/features/settings/sample-models";

/** Headless Doctor entry: mocked report, no daemon (Anton: skip load waits). */
mount(() => (
  <Window id="main">
    <DoctorScreen report={SAMPLE_DOCTOR_REPORT} providers={SAMPLE_PROVIDERS} />
  </Window>
));
