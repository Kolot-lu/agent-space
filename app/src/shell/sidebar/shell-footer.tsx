import { SidebarFooter, type SidebarFooterItem } from "../../features/workspace";
import type { AppSession } from "../app-session";
import { footerHints } from "./footer-hints";

/** Footer item of the page in the main area, if it is one. */
export function activeFooterItem(session: AppSession): SidebarFooterItem | null {
  switch (session.screen()) {
    case "commands":
      return "commands";
    case "settings":
      switch (session.settingsSection()) {
        case "devices":
          return "devices";
        case "providers":
          return "providers";
        default:
          return "settings";
      }
    default:
      return null;
  }
}

/**
 * Sidebar footer of the app shell: Devices, Commands, Settings, Providers with short live hints.
 */
export function ShellSidebarFooter(props: { readonly session: AppSession }) {
  const session = props.session;
  const hints = () =>
    footerHints({
      devices: session.devices.registry.entries(),
      runs: session.commands.runs() ?? [],
      providers: session.providerSetup.statuses() ?? [],
    });
  return (
    <SidebarFooter
      active={activeFooterItem(session)}
      devicesHint={hints().devices}
      commandsHint={hints().commands}
      providersHint={hints().providers}
      onSelectDevices={() => session.openSettings("devices")}
      onSelectCommands={session.nav.openCommands}
      onSelectSettings={() => session.openSettings("models")}
      onSelectProviders={session.nav.openProviders}
    />
  );
}
