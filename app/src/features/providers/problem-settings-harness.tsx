import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { ProvidersSettings } from "../settings/providers-settings";
import { createGitSetupStore } from "./git-store";
import { storeWithProblems } from "./problem-pages-store";

mount(() => (
  <Window id="main">
    <View class="flex-1 bg-background">
      <ProvidersSettings store={storeWithProblems()} gitSetup={createGitSetupStore()} />
    </View>
  </Window>
));
