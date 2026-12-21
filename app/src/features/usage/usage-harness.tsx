import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createCommandsStore } from "../commands";
import {
  AppSettingsShell,
  type AppSettingsSection,
} from "../settings";
import { TopBar } from "../../shell/top-bar";
import { USAGE_NOW_MS } from "../../shell/usage-sample";
import { createUsageSession } from "../../shell/usage-session";
import { createUsageFakeClient } from "./usage-fake-client";
import {
  USAGE_ACCOUNT,
  USAGE_PROVIDERS,
  USAGE_PROJECTS,
  USAGE_SUMMARY,
} from "./usage-fixtures";

export type UsageHarnessMode =
  | "page"
  | "empty"
  | "nav"
  | "popover"
  | "shot"
  | "shot-empty";

/** Settings › Usage harness with a fake daemon. */
export function mountUsageHarness(mode: UsageHarnessMode): void {
  function Harness() {
    const empty = mode === "empty" || mode === "shot-empty";
    const hideLog = mode === "shot" || mode === "shot-empty";
    const fake = createUsageFakeClient({ empty });
    const section = signal<AppSettingsSection>(
      mode === "nav" ? "models" : "usage",
    );
    const commands = createCommandsStore();
    if (mode === "popover") {
      const tokenUsage = createUsageSession();
      tokenUsage.seed(USAGE_SUMMARY, []);
      return (
        <View class="flex-1 bg-background">
          <TopBar
            screen="settings"
            status="open"
            detail=""
            showBrand
            devMode={false}
            showProjects
            usage={USAGE_ACCOUNT}
            usageProviders={USAGE_PROVIDERS}
            usageNowMs={USAGE_NOW_MS}
            todayTokens={tokenUsage.summary()?.today ?? null}
            onProviders={() => undefined}
            onSettings={() => undefined}
            onGallery={() => undefined}
            onProjects={() => undefined}
            onPanic={() => undefined}
          />
        </View>
      );
    }
    return (
      <View class="flex-1 bg-background">
        <If when={fake.ready()}>
          <AppSettingsShell
            client={fake.client}
            commands={commands}
            section={section()}
            onSectionChange={(next) => section.set(next)}
            projects={USAGE_PROJECTS}
            nowMs={USAGE_NOW_MS}
          />
        </If>
        <If when={!hideLog}>
          <Text
            testID="usage-harness-log"
            class="px-2 py-1 text-[11px] text-muted-foreground"
          >
            {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
          </Text>
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="main" title="Usage">
      <Harness />
    </Window>
  ));
}
