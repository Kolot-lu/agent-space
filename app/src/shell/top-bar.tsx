import { Text } from "nsh";
import { Button, Mark, Panel, PRODUCT_NAME, StatusDot } from "../ui";
import type { ConnStatus } from "../api";
import type { AppScreen } from "./app-session";

export type TopBarProps = {
  readonly screen: AppScreen;
  readonly status: ConnStatus;
  readonly detail: string;
  /** Sidebar already carries the brand on the workspace screen. */
  readonly showBrand: boolean;
  /** Gallery and daemon version text; off in a normal build. */
  readonly devMode: boolean;
  /** Projects once Providers has a usable provider and git. */
  readonly showProjects: boolean;
  readonly onProviders: () => void;
  readonly onSettings: () => void;
  readonly onCommands?: () => void;
  readonly onGallery: () => void;
  readonly onProjects: () => void;
};

/**
 * App chrome: optional product mark + connection status + screen shortcuts.
 */
export function TopBar(props: TopBarProps) {
  function connected(): boolean {
    return props.status === "open";
  }
  function showDev(): boolean {
    return props.devMode;
  }
  return (
    <Panel class="mx-4 mt-3 px-3 py-2 flex-row items-center gap-3" elevated>
      <If when={props.showBrand}>
        <Mark size={16} testID="app-mark" />
      </If>
      <If when={props.showBrand}>
        <Text class="text-[13px] font-semibold text-foreground" testID="app-title">
          {PRODUCT_NAME}
        </Text>
      </If>
      <If when={showDev()}>
        <Text testID="conn-status" class="text-[12px] text-muted-foreground">
          status: {props.status}
        </Text>
        <Text testID="conn-detail" class="text-[12px] text-fg-3 flex-1 truncate">
          {props.detail}
        </Text>
      </If>
      <If when={!showDev() && !connected()}>
        <StatusDot
          toneClass="bg-s-fail"
          accessibilityLabel="Daemon not connected"
          testID="conn-indicator"
        />
        <Text testID="conn-offline" class="text-[12px] text-muted-foreground flex-1">
          Not connected
        </Text>
      </If>
      <If when={!showDev() && connected()}>
        <Text class="flex-1" />
      </If>
      <If when={props.showProjects && props.screen !== "projects"}>
        <Button
          icon="list"
          label="Projects"
          size="sm"
          variant="ghost"
          testID="nav-projects"
          onPress={props.onProjects}
        />
      </If>
      <If when={props.screen !== "doctor"}>
        <Button
          icon="doctor"
          label="Providers"
          size="sm"
          variant="ghost"
          testID="nav-providers"
          onPress={props.onProviders}
        />
      </If>
      <If when={props.screen !== "commands" && props.onCommands != null}>
        <Button
          icon="terminal"
          label="Commands"
          size="sm"
          variant="ghost"
          testID="nav-commands"
          onPress={props.onCommands}
        />
      </If>
      <If when={props.screen !== "settings"}>
        <Button
          icon="sliders"
          label="Settings"
          size="sm"
          variant="ghost"
          testID="nav-settings"
          onPress={props.onSettings}
        />
      </If>
      <If when={showDev() && props.screen !== "gallery"}>
        <Button
          label="Gallery"
          size="sm"
          variant="ghost"
          testID="nav-gallery"
          onPress={props.onGallery}
        />
      </If>
    </Panel>
  );
}
