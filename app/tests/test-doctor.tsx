import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { DoctorScreen, SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";

/** Headless Doctor entry: mocked report, no daemon (Anton: skip load waits). */
mount(() => (
  <Window id="main">
    <DoctorScreen report={SAMPLE_DOCTOR_REPORT} />
  </Window>
));
