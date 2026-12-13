import { View } from "nsh";
import { AppRoutes } from "./app-routes";
import type { AppSession } from "./app-session";
import { TopBar } from "./top-bar";

/**
 * Top bar + routed screens. Brand is hidden on the workspace (sidebar has it).
 */
export function AppShell(props: { readonly session: AppSession }) {
  const session = props.session;
  const screen = session.screen();
  return (
    <View class="flex-1 bg-background">
      <TopBar
        screen={screen}
        status={session.status()}
        detail={session.detail()}
        showBrand={screen !== "workspace"}
        onDoctor={() => session.screen.set("doctor")}
        onSettings={() => session.screen.set("settings")}
        onGallery={() => session.screen.set("gallery")}
      />
      <AppRoutes session={session} />
    </View>
  );
}
