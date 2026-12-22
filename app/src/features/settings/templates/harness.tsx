import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Command } from "../../../generated";
import { SAMPLE_WORKSPACE_PROJECT } from "../../workspace/sample-agents";
import { createToolingFake } from "../../tooling/tooling-fake";
import { createCommandsStore } from "../../commands";
import { AppSettingsShell } from "../app-settings-shell";
import { createTemplatesDaemon } from "./fixtures";

/** Settings → Templates inside the real shell, on a fake daemon with neutral sample data. */
export function mountTemplatesHarness(): void {
  function Harness() {
    const answer = createTemplatesDaemon();
    const daemon = createToolingFake("templates-harness", (command: Command) => answer(command));
    return (
      <View class="flex-1 bg-background">
        <If when={daemon.ready()}>
          <AppSettingsShell
            client={daemon.client}
            commands={createCommandsStore()}
            section="templates"
            onSectionChange={() => undefined}
            projects={[SAMPLE_WORKSPACE_PROJECT]}
            currentProject={SAMPLE_WORKSPACE_PROJECT}
          />
        </If>
        <Text testID="templates-harness-log" class="absolute h-px w-px opacity-0">
          {() => daemon.commandLog()}
        </Text>
      </View>
    );
  }
  mount(() => (
    <Window id="main" title="Templates">
      <Harness />
    </Window>
  ));
}
