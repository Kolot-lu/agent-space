import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { TopBar } from "../src/shell/top-bar";

/** Headless smoke entry: no daemon spawn (see App.tsx for real bootstrap). */
function Chrome() {
  return (
    <View class="flex-1 bg-background">
      <TopBar
        screen="doctor"
        status="idle"
        detail="starting"
        showBrand
        devMode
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
    <Chrome />
  </Window>
));
