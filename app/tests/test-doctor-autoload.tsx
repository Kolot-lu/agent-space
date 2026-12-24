import { mount } from "nsh";
import { Window } from "nsh/desktop";
import type { DaemonClient } from "../src/api";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import { AppShell } from "../src/shell/app-shell";
import { createAppSession } from "../src/shell/app-session";
import { loadDoctor } from "../src/shell/session-loads";

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function fakeDoctorClient(): DaemonClient {
  return {
    status: "open",
    request: async () => {
      await delay(30);
      return { status: "success", output: { type: "doctor", report: SAMPLE_DOCTOR_REPORT } };
    },
  } as unknown as DaemonClient;
}

/**
 * Shell on Doctor: fake client returns a report after start, no Re-check tap.
 */
function Autoload() {
  const session = createAppSession();
  const client = fakeDoctorClient();
  session.clientRef.set(client);
  session.status.set("open");
  session.screen.set("doctor");
  void loadDoctor(
    {
      report: session.report,
      doctorError: session.doctorError,
      doctorLoading: session.doctorLoading,
    },
    client,
  );
  return <AppShell session={session} />;
}

mount(() => (
  <Window id="main">
    <Autoload />
  </Window>
));
