import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SHOP_AGENTS, SHOP_PROJECT } from "../repositories/sample-fixtures";
import { Button } from "../../ui";
import { createToolingFake } from "../tooling/tooling-fake";
import type { ForgeLinkDto } from "../../generated";
import { FORGE_TASKS, PR_LINK, PR_TASK, forgeAnswer, prLinks } from "./forge-pr-fixtures";
import { TasksScreen } from "./tasks-screen";

/** Real Tasks screen over a fake daemon with a connected forge. */
function Harness() {
  const links = signal<ForgeLinkDto[]>(prLinks());
  const fake = createToolingFake("forge-pr-harness", (command) =>
    forgeAnswer(command, links),
  );
  const [first] = prLinks();
  const push = (change: Partial<ForgeLinkDto>) =>
    fake.emit({
      type: "forge_changed",
      project: SHOP_PROJECT.id,
      link: { ...first!, id: PR_LINK, task: PR_TASK, ...change },
    });
  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center gap-2 px-3 py-1">
        <View class="flex-1" />
        <If when={fake.commandLog().includes("sync_forge_now")}>
          <Text testID="forge-pr-log" class="text-[11px] text-muted-foreground">
            {'"type":"sync_forge_now"'}
          </Text>
        </If>
        <Button testID="forge-pr-fail" label="CI fails" size="sm" onPress={() => push({ ci: { type: "failure", checks: ["unit"] } })} />
        <Button testID="forge-pr-block" label="Block" size="sm" onPress={() => push({ blocked: "review required" })} />
      </View>
      <If when={fake.ready()}>
        <TasksScreen
          project={SHOP_PROJECT}
          tasks={FORGE_TASKS}
          agents={SHOP_AGENTS}
          client={fake.client}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="forge-pr-harness">
    <Harness />
  </Window>
));
