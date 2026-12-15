import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { ProjectsScreen } from "../src/features/projects";

/**
 * Headless cancel flow: picker returns null; create must not run.
 */
function Harness() {
  const createCount = signal(0);

  return (
    <View class="flex-1">
      <Text testID="create-count">{String(createCount())}</Text>
      <ProjectsScreen
        projects={[]}
        onCreated={async () => {
          createCount.update((n) => n + 1);
        }}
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
