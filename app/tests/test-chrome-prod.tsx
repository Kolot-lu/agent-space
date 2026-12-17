import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { TopBar } from "../src/shell/top-bar";

/** Normal (non-dev) chrome: no Gallery, no daemon version string. */
function ChromeProd() {
  return (
    <View class="flex-1 bg-background">
      <TopBar
        screen="settings"
        status="idle"
        detail="daemon 0.0.0"
        showBrand
        devMode={false}
        showProjects={false}
        onProviders={() => {}}
        onSettings={() => {}}
        onGallery={() => {}}
        onProjects={() => {}}
        onPanic={() => {}}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <ChromeProd />
  </Window>
));
