import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { DoctorScreen } from "../src/features/doctor";

/** Headless Doctor error entry: daemon unreachable EmptyState. */
mount(() => (
  <Window id="main">
    <DoctorScreen report={null} error="connection refused" />
  </Window>
));
