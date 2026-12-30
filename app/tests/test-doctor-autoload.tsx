import { mount } from "nsh";
import { Window } from "nsh/desktop";
import type { DaemonClient } from "../src/api";
import { DoctorScreen, SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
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
 * Diagnostics page: fake client returns a report after start, no Re-check tap.
 */
function Autoload() {
  const session = createAppSession();
  const client = fakeDoctorClient();
  session.clientRef.set(client);
  session.status.set("open");
  void loadDoctor(
    {
      report: session.report,
      doctorError: session.doctorError,
      doctorLoading: session.doctorLoading,
    },
    client,
  );
  return (
    <DoctorScreen
      variant="diagnostics"
      report={session.report()}
      error={session.doctorError()}
      loading={session.doctorLoading()}
    />
  );
}

mount(() => (
  <Window id="main">
    <Autoload />
  </Window>
));
