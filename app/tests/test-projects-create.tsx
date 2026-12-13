import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  ProjectsScreen,
  type CreateProjectInput,
} from "../src/features/projects";

/**
 * Headless create flow: Browse uses injected picker; Create records the payload.
 */
function Harness() {
  const lastCreate = signal("none");
  const pickCalls = signal(0);

  async function pickFolder(): Promise<string | null> {
    pickCalls.update((n) => n + 1);
    return "/tmp/demo-project";
  }

  async function onCreate(input: CreateProjectInput): Promise<void> {
    lastCreate.set(`${input.name}|${input.path}`);
  }

  return (
    <View class="flex-1">
      <Text testID="create-log">{lastCreate()}</Text>
      <Text testID="pick-log">{String(pickCalls())}</Text>
      <ProjectsScreen
        projects={[]}
        onCreate={onCreate}
        pickFolder={pickFolder}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
