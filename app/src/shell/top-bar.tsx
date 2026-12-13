import { Text } from "nsh";
import { Button, Mark, Panel, PRODUCT_NAME } from "../ui";
import type { ConnStatus } from "../api";
import type { AppScreen } from "./app-session";

export type TopBarProps = {
  readonly screen: AppScreen;
  readonly status: ConnStatus;
  readonly detail: string;
  /** Sidebar already carries the brand on the workspace screen. */
  readonly showBrand: boolean;
  readonly onDoctor: () => void;
  readonly onSettings: () => void;
  readonly onGallery: () => void;
};

/**
 * App chrome: optional product mark + connection status + screen shortcuts.
 */
export function TopBar(props: TopBarProps) {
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
      <Text testID="conn-status" class="text-[12px] text-muted-foreground">
        status: {props.status}
      </Text>
      <Text testID="conn-detail" class="text-[12px] text-fg-3 flex-1 truncate">
        {props.detail}
      </Text>
      <If when={props.screen !== "doctor"}>
        <Button
          icon="doctor"
          label="Doctor"
          size="sm"
          variant="ghost"
          testID="nav-doctor"
          onPress={props.onDoctor}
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
      <If when={props.screen !== "gallery"}>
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
