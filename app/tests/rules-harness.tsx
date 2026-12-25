import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { sampleProject } from "../src/api/sample-project";
import { RulesScreen, createRulesController } from "../src/features/rules";
import { AgentsSidebar, SAMPLE_AGENTS } from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
import {
  bindRulesFakeDaemon,
  defaultRulesFakeState,
} from "./rules-fake-daemon";
import { RULE_IDS, RULES_NOW_MS } from "./rules-sample";

export type RulesHarnessView =
  | "full"
  | "empty"
  | "no-sources"
  | "approve-fail"
  | "reject-fail"
  | "no-coordinator"
  | "batch";

/**
 * Fake-daemon Rules harness for interaction tests and screenshots.
 */
export function mountRulesView(view: RulesHarnessView): void {
  function Harness() {
    const commandLog = signal("");
    const clipboardLog = signal("");
    const project = sampleProject();
    const state = defaultRulesFakeState(
      view === "empty",
      view === "no-sources" ? [] : undefined,
    );
    if (view === "approve-fail") {
      state.approveFailAfter = 1;
    }
    if (view === "reject-fail") {
      state.rejectFailAfter = 1;
    }
    state.noCoordinator = view === "no-coordinator";
    if (view === "batch") {
      state.lastBatch = {
        batch_id: "batch-1",
        at_ms: RULES_NOW_MS - 4 * 60_000,
        approved: 2,
        rejected: 140,
        undoable: 141,
      };
    }
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const fake = bindRulesFakeDaemon({
      socket,
      state,
      onCommand: (command) => {
        commandLog.set(`${commandLog()} ${JSON.stringify(command)}`);
      },
    });
    client.start();
    const controller = createRulesController({
      getClient: () => client,
      getProjectId: () => project.id,
      nowMs: () => RULES_NOW_MS,
      writeClipboard: async (text) => {
        clipboardLog.set(text);
        return "written";
      },
    });

    return (
      <View testID="rules-harness" class="flex-1 flex-col bg-background">
        <TopBar
          screen="workspace"
          status="open"
          detail="connected"
          showBrand={false}
          devMode={false}
          project={project}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onPanic={() => undefined}
        />
        <View class="flex-1 flex-row min-h-0">
          <AgentsSidebar
            project={project}
            agents={SAMPLE_AGENTS}
            selection={{ type: "rules" }}
          />
          <RulesScreen
            project={project}
            client={client}
            controller={controller}
          />
        </View>
        <View
          testID="rules-push-changed"
          class="h-px w-px overflow-hidden"
          onPress={() => {
            if (state.active[0] != null) {
              state.active = [
                {
                  ...state.active[0],
                  title: "Use thiserror in libraries, anyhow only in the daemon (live)",
                },
                ...state.active.slice(1),
              ];
            }
            fake.pushRulesChanged();
          }}
        />
        <View
          testID="rules-fail-import"
          class="h-px w-px overflow-hidden"
          onPress={() => {
            state.importError = "Title is required.";
          }}
        />
        <View
          testID="rules-select-retired"
          class="h-px w-px overflow-hidden"
          onPress={() => controller.select(RULE_IDS.retiredHook)}
        />
        <Text testID="rules-command-log" class="h-px opacity-0">
          {commandLog()}
        </Text>
        <Text testID="rules-clipboard-log" class="h-px opacity-0">
          {clipboardLog()}
        </Text>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
