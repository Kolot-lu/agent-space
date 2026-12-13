import { View } from "nsh";
import { doctorAllowsContinue } from "../features/doctor";
import { isDevMode } from "../dev-mode";
import { AppRoutes } from "./app-routes";
import type { AppSession } from "./app-session";
import { TopBar } from "./top-bar";

/**
 * Top bar + routed screens. Brand is hidden on the workspace (sidebar has it).
 */
export function AppShell(props: { readonly session: AppSession }) {
  const session = props.session;
  return (
    <View class="flex-1 bg-background">
      <TopBar
        screen={session.screen()}
        status={session.status()}
        detail={session.detail()}
        showBrand={session.screen() !== "workspace"}
        devMode={isDevMode()}
        showProjects={doctorAllowsContinue(session.report())}
        onDoctor={() => session.screen.set("doctor")}
        onSettings={() => session.screen.set("settings")}
        onGallery={() => session.screen.set("gallery")}
        onProjects={session.goToProjects}
      />
      <AppRoutes session={session} />
    </View>
  );
}
