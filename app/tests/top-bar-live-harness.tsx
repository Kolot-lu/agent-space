import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { TopBar } from "../src/shell/top-bar";
import { SHOP_PROJECT } from "../src/features/repositories/sample-fixtures";
import { Button } from "../src/ui";

const ram = signal(42);
const cpu = signal(28);

/** Top bar with RAM / CPU values the buttons change while it stays mounted. */
mount(() => (
  <Window id="main" title="Top bar">
    <View class="flex-1 bg-background">
      <TopBar
        screen="workspace"
        status="open"
        detail=""
        showBrand
        devMode={false}
        project={SHOP_PROJECT}
        projects={[SHOP_PROJECT]}
        ramPercent={ram()}
        cpuPercent={cpu()}
        onGallery={() => undefined}
        onProjects={() => undefined}
        onPanic={() => undefined}
      />
      <View class="flex-row gap-2 p-4">
        <Button
          label="Next sample"
          testID="sample-next"
          onPress={() => {
            ram.set(88);
            cpu.set(73);
          }}
        />
      </View>
    </View>
  </Window>
));
