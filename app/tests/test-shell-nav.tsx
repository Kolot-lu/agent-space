import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import { AppShell } from "../src/shell/app-shell";
import { createAppSession } from "../src/shell/app-session";

/**
 * Starts on Settings with a passing Doctor report so Projects and Doctor nav show.
 */
function Nav() {
  const session = createAppSession();
  session.doctorLoading.set(false);
  session.report.set(SAMPLE_DOCTOR_REPORT);
  session.status.set("open");
  session.screen.set("settings");
  return <AppShell session={session} />;
}

mount(() => (
  <Window id="main">
    <Nav />
  </Window>
));
