import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { createGitSetupStore } from "./git-store";
import { storeWithProblems } from "./problem-pages-store";
import { ProvidersScreen } from "./providers-screen";

mount(() => (
  <Window id="main">
    <View class="flex-1 bg-background">
      <ProvidersScreen store={storeWithProblems()} gitSetup={createGitSetupStore()} variant="page" />
    </View>
  </Window>
));
