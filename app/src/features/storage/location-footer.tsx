import { Text, View } from "nsh";
import { Button, Icon, Panel, displayHomePath } from "../../ui";
import type { StorageController } from "./controller";

export type LocationFooterProps = {
  readonly root: string;
  readonly controller: StorageController;
};

/**
 * Zone path and Change location. Show in Finder is omitted: nsh has no
 * folder-reveal API and Data settings already hides the same control.
 */
export function LocationFooter(props: LocationFooterProps) {
  return (
    <Panel
      testID="storage-location"
      class="px-3.5 py-2.5 flex-row items-center gap-2.5 flex-wrap"
    >
      <Icon name="folder" size={16} color="fg-2" decorative />
      <View class="flex-1 min-w-[220px]">
        <Text class="text-[12px] text-muted-foreground">Storage location</Text>
        <Text
          testID="storage-location-path"
          class="font-mono text-[12px] text-foreground"
        >
          {displayHomePath(props.root)}
        </Text>
      </View>
      <Button
        label="Change location…"
        size="sm"
        variant="ghost"
        testID="storage-change-location"
        onPress={props.controller.openLocation}
      />
    </Panel>
  );
}
