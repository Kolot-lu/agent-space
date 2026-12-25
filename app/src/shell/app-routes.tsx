import { View } from "nsh";
import { LoadingIndicator } from "../ui";
import type { AppSession } from "./app-session";
import { SessionProviders } from "./session-providers";
import { ShellLayout } from "./shell-layout";

/**
 * Screen body under the top bar: Starting and the first-run welcome fill the window; every
 * other page lives in the sidebar layout.
 */
export function AppRoutes(props: { readonly session: AppSession }) {
  const session = props.session;
  const fullWindow = (): boolean =>
    session.screen() === "starting" || session.screen() === "welcome";
  return (
    <View class="flex-1 min-h-0">
      <If when={session.screen() === "starting"}>
        <View testID="app-starting" class="flex-1 items-center justify-center bg-background">
          <LoadingIndicator label="Starting" />
        </View>
      </If>
      <If when={session.screen() === "welcome"}>
        <SessionProviders session={session} variant="welcome" />
      </If>
      <If when={!fullWindow()}>
        <ShellLayout session={session} />
      </If>
    </View>
  );
}
