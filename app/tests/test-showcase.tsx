import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import { SAMPLE_SETUP_STATUSES } from "../src/features/providers";
import { SAMPLE_PROVIDERS } from "../src/features/settings/sample-models";
import { createAppSession } from "../src/shell/app-session";
import { AppShell } from "../src/shell/app-shell";
import { createFakeDevice } from "../src/shell/devices/fake-device";
import { PROJECT, showcaseAnswer } from "./showcase-data";

/** The whole app on a fake daemon that runs the sample project, opened on its Feed. */
function Harness() {
  const ready = signal(false);
  const fake = createFakeDevice({ answer: showcaseAnswer });
  fake.client.start();
  // No other devices: nothing of this computer is read.
  const session = createAppSession(undefined, { connect: async () => null });
  session.doctorLoading.set(false);
  session.report.set(SAMPLE_DOCTOR_REPORT);
  session.providers.set([...SAMPLE_PROVIDERS]);
  session.providerSetup.seed([SAMPLE_SETUP_STATUSES.ready!]);
  session.status.set("open");
  session.localClient.set(fake.client);
  session.clientRef.set(fake.client);
  session.projects.set([PROJECT]);
  // Screens read as they mount: show them once the fake daemon said welcome.
  setTimeout(() => {
    fake.welcome();
    setTimeout(() => {
      session.openProject(PROJECT);
      void session.commands.loadAll(fake.client);
      ready.set(true);
    }, 20);
  }, 5);
  return (
    <View class="flex-1 bg-background">
      <If when={ready()}>
        <AppShell session={session} />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
