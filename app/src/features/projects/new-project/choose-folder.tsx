import { Text, View } from "nsh";
import { Button } from "../../../ui";

/**
 * Empty state: choose a folder via Browse (folder drop is not supported yet).
 */
export function ChooseFolder(props: {
  readonly busy: boolean;
  readonly onBrowse: () => void;
}) {
  return (
    <View
      testID="projects-create-choose"
      class="items-center gap-2 rounded-(--radius-panel) border border-dashed border-border bg-muted/40 px-4 py-7"
    >
      <Text class="text-[14px] leading-[20px] font-semibold text-foreground">
        Choose a folder
      </Text>
      <Text class="text-[13px] leading-[18px] text-muted-foreground text-center">
        Pick the folder with your code, or an empty folder for something new.
      </Text>
      <Button
        label="Browse…"
        variant="primary"
        testID="projects-create-browse"
        class="mt-1 self-center"
        onPress={props.onBrowse}
        disabled={props.busy}
        busy={props.busy}
      />
    </View>
  );
}
