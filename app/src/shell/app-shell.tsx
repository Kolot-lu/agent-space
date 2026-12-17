import { View } from "nsh";
import { providersAllowContinue } from "../features/providers";
import { isDevMode } from "../dev-mode";
import { AppRoutes } from "./app-routes";
import type { AppSession } from "./app-session";
import {
  OutdatedDaemonBanner,
  OutdatedDaemonConfirmSheet,
} from "./outdated-daemon";
import { TopBar } from "./top-bar";

/**
 * Top bar + routed screens. Project view has no top bar (sidebar carries the brand).
 */
export function AppShell(props: { readonly session: AppSession }) {
  const session = props.session;
  return (
    <View class="flex-1 bg-background">
      <If when={session.screen() !== "workspace"}>
        <TopBar
          screen={session.screen()}
          status={session.status()}
          detail={session.detail()}
          showBrand
          devMode={isDevMode()}
          showProjects={providersAllowContinue(session.providerSetup.statuses())}
          onProviders={() => session.screen.set("doctor")}
          onSettings={() => session.screen.set("settings")}
          onCommands={() => session.screen.set("commands")}
          onGallery={() => session.screen.set("gallery")}
          onProjects={session.goToProjects}
        />
      </If>
      <OutdatedDaemonBanner controller={session.outdatedDaemon} />
      <AppRoutes session={session} />
      <OutdatedDaemonConfirmSheet controller={session.outdatedDaemon} />
    </View>
  );
}
