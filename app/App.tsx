import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  createDaemonClient,
  defaultDaemonDataDir,
  ensureDaemonRunning,
  loadOrCreateUiToken,
  type ConnStatus,
  type DaemonClient,
} from "./src/api";
import type { DoctorReport } from "./src/generated";
import { DoctorScreen } from "./src/features/doctor";
import { GalleryScreen } from "./src/features/gallery/gallery-screen";
import { Panel } from "./src/ui";

type AppScreen = "doctor" | "gallery";

/**
 * Shell: daemon client + Doctor first-run; gallery remains a temporary Continue target.
 */
function App() {
  const status = signal<ConnStatus>("idle");
  const detail = signal("starting");
  const screen = signal<AppScreen>("doctor");
  const report = signal<DoctorReport | null>(null);
  const doctorError = signal<string | null>(null);
  const doctorLoading = signal(false);
  const clientRef = signal<DaemonClient | null>(null);

  async function loadDoctor(client: DaemonClient): Promise<void> {
    doctorLoading.set(true);
    doctorError.set(null);
    try {
      const outcome = await client.request({ type: "doctor" });
      if (outcome.status === "failure") {
        report.set(null);
        doctorError.set(outcome.error.message);
        return;
      }
      if (outcome.output.type !== "doctor") {
        report.set(null);
        doctorError.set(`unexpected doctor outcome: ${outcome.output.type}`);
        return;
      }
      report.set(outcome.output.report);
      doctorError.set(null);
    } catch (error) {
      report.set(null);
      doctorError.set(error instanceof Error ? error.message : String(error));
    } finally {
      doctorLoading.set(false);
    }
  }

  void (async () => {
    try {
      const dataDir = defaultDaemonDataDir();
      const token = await loadOrCreateUiToken(dataDir);
      detail.set("ensuring daemon");
      await ensureDaemonRunning({ dataDir, token });
      const client = createDaemonClient({
        token,
        onStatus: (next) => {
          status.set(next);
          if (next === "closed" || next === "error") {
            doctorError.set(doctorError() ?? "daemon connection lost");
          }
        },
        onError: (error) => {
          detail.set(`${error.kind}: ${error.message}`);
          doctorError.set(error.message);
        },
        onWelcome: (info) => {
          detail.set(`daemon ${info.daemonVersion}`);
          void loadDoctor(client);
        },
      });
      clientRef.set(client);
      client.start();
    } catch (error) {
      status.set("error");
      const message = error instanceof Error ? error.message : String(error);
      detail.set(message);
      doctorError.set(message);
      doctorLoading.set(false);
    }
  })();

  function recheck(): void {
    const client = clientRef();
    if (client == null || client.status !== "open") {
      doctorError.set(doctorError() ?? "daemon unreachable");
      return;
    }
    void loadDoctor(client);
  }

  return (
    <View class="flex-1 bg-background">
      <Panel class="mx-4 mt-3 px-3 py-2 flex-row items-center gap-3" elevated>
        <Text class="text-[13px] font-semibold text-foreground" testID="app-title">
          Agent Space
        </Text>
        <Text testID="conn-status" class="text-[12px] text-muted-foreground">
          status: {status()}
        </Text>
        <Text testID="conn-detail" class="text-[12px] text-fg-3 flex-1 truncate">
          {detail()}
        </Text>
      </Panel>
      <If when={screen() === "doctor"}>
        <DoctorScreen
          report={report()}
          error={doctorError()}
          loading={doctorLoading()}
          onRecheck={recheck}
          onContinue={() => screen.set("gallery")}
        />
      </If>
      <If when={screen() === "gallery"}>
        <GalleryScreen />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <App />
  </Window>
));
