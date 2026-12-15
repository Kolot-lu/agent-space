import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { createProjectSheetState } from "../src/features/projects/create-project-state";
import { CreateProjectSheet } from "../src/features/projects/create-project-sheet";
import { FIXTURE_NO_COMMITS } from "../src/features/projects/new-project/sheet-harness";

function Harness() {
  const sheet = createProjectSheetState({
    onCreated: async () => undefined,
  });
  sheet.openSheet();
  sheet.seedReady("/tmp/new-idea", FIXTURE_NO_COMMITS);
  sheet.chooseCreateFirstCommit();
  return (
    <View class="flex-1 bg-background p-4">
      <Text testID="create-log">idle</Text>
      <CreateProjectSheet sheet={sheet} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
