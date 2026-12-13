import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  ProjectsScreen,
  type CreateProjectInput,
} from "../src/features/projects";

/**
 * Headless cancel flow: picker returns null; CreateProject must not run.
 */
function Harness() {
  const createCount = signal(0);

  async function onCreate(_input: CreateProjectInput): Promise<void> {
    createCount.update((n) => n + 1);
  }

  return (
    <View class="flex-1">
      <Text testID="create-count">{String(createCount())}</Text>
      <ProjectsScreen
        projects={[]}
        onCreate={onCreate}
        pickFolder={async () => null}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
