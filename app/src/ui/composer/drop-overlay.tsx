import { Text, View } from "nsh";
import { Icon } from "../icons";

export type DropOverlayProps = {
  readonly fileCount: number;
  readonly names: readonly string[];
  readonly targetName: string;
  readonly testID?: string;
};

/**
 * Dashed overlay shown while files are dragged over a chat.
 */
export function DropOverlay(props: DropOverlayProps) {
  const summary = () => {
    const names = props.names.filter((name) => name !== "").join(", ");
    const count =
      props.fileCount === 1 ? "1 file" : `${props.fileCount} files`;
    const named = names !== "" ? `${count} · ${names}` : count;
    return `${named} · sent to ${props.targetName}`;
  };
  return (
    <View
      testID={props.testID ?? "chat-drop-overlay"}
      accessibilityLabel="Drop files to attach"
      class="absolute inset-2.5 rounded-(--radius-dialog) border-2 border-dashed border-accent bg-accent-soft items-center justify-center gap-2 z-10"
    >
      <Icon name="file" size={20} color="accent" decorative />
      <Text class="text-[16px] leading-[20px] font-semibold text-accent">
        Drop files to attach
      </Text>
      <Text class="text-[12px] leading-[16px] text-accent">{summary()}</Text>
    </View>
  );
}
