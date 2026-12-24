import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { BackgroundServiceCard } from "../src/features/settings";
import {
  BackgroundStatus,
  QuitDialog,
  createBackgroundSession,
  interceptQuit,
  nshQuitApp,
} from "../src/shell/background";
import {
  fakeDaemonOps,
  fakeDaemonState,
  openFakeClient,
} from "../src/shell/background/fake-quit";
import { TopBar } from "../src/shell/top-bar";

export type BackgroundHarnessView = "background" | "stopped" | "idle" | "quit";

const THREE_HOURS_MS = 3 * 60 * 60 * 1000 + 12 * 60 * 1000;

/**
 * Top bar service status, Settings › Background service card and the quit dialog over a fake
 * daemon; the quit request goes through the real `Application` hook.
 */
export function mountBackgroundView(view: BackgroundHarnessView): void {
  function Harness() {
    const busy = view !== "idle";
    const state = fakeDaemonState({ working: busy ? 2 : 0, commands: busy ? 1 : 0, sidecar: true });
    const client = openFakeClient();
    const background = createBackgroundSession({
      localClient: () => client,
      reconnect: async () => background.bindClient(client, run),
      app: nshQuitApp(),
      ops: fakeDaemonOps(state),
    });
    const now = Date.now();
    const run = {
      startedBy: "app" as const,
      startedAtMs: view === "idle" ? now : now - THREE_HOURS_MS,
    };
    background.bindClient(client, run);
    interceptQuit(nshQuitApp(), () => void background.requestQuit());
    if (view === "quit") {
      void background.requestQuit();
    }
    if (view === "stopped") {
      state.working = 0;
      state.commands = 0;
      void background.requestStopService();
    }
    return (
      <View testID="background-harness" class="flex-1 bg-background">
        <TopBar
          screen="settings"
          status={background.service() === "running" ? "open" : "closed"}
          detail=""
          showBrand
          devMode={false}
          showProjects
          serviceStatus={<BackgroundStatus background={background} onOpen={() => {}} />}
          onProviders={() => {}}
          onSettings={() => {}}
          onGallery={() => {}}
          onProjects={() => {}}
          onPanic={() => {}}
        />
        <View class="flex-1 px-8 py-6 gap-4 max-w-[760px]">
          <BackgroundServiceCard
            model={background}
            connected={background.service() !== "stopped"}
            liveAgents={view === "stopped" ? 0 : 3}
            nowMs={() => now}
          />
        </View>
        <QuitDialog background={background} />
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
