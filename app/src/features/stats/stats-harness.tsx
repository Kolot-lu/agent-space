import { Window } from "nsh/desktop";
import { mount, signal, Text, View } from "nsh";
import {
  type AppSettingsSection,
  AppSettingsShell,
} from "../settings";
import { createCommandsStore } from "../commands";
import { STATS_PROJECTS } from "./stats-fixtures";
import { createStatsFakeClient } from "./stats-fake-client";

export type StatsHarnessMode =
  | "page"
  | "empty"
  | "nav"
  | "apply-error"
  | "shot"
  | "shot-empty";

/** Settings › Model stats harness with a fake daemon. */
export function mountStatsHarness(mode: StatsHarnessMode): void {
  function Harness() {
    const fake = createStatsFakeClient({
      empty: mode === "empty" || mode === "shot-empty",
      applyError: mode === "apply-error" ? "role model rejected" : undefined,
    });
    const section = signal<AppSettingsSection>(
      mode === "nav" ? "models" : "stats",
    );
    const showLog = mode !== "shot" && mode !== "shot-empty";
    const commands = createCommandsStore();
    return (
      <View class="flex-1 bg-background">
        <If when={fake.ready()}>
          <AppSettingsShell
            projects={STATS_PROJECTS}
            client={fake.client}
            commands={commands}
            section={section()}
            onSectionChange={(next) => section.set(next)}
          />
        </If>
        <If when={showLog}>
          <View class="px-2 py-1">
            <Text
              testID="stats-harness-log"
              class="text-[11px] text-muted-foreground"
            >
              {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
            </Text>
          </View>
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="main" title="Model stats">
      <Harness />
    </Window>
  ));
}
