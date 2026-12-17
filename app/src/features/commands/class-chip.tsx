import { Text, View } from "nsh";
import type { CommandClass } from "../../generated";
import { Icon, type IconName } from "../../ui";
import { classLabel } from "./format";

export type ClassChipProps = {
  readonly cls: CommandClass;
  readonly testID?: string;
};

const CLASS_ICON: Record<CommandClass, IconName> = {
  test: "bug",
  e2e: "eye",
  build: "wrench",
  server: "activity",
  other: "terminal",
};

/**
 * Compact class chip (Test / E2E / Build / …).
 */
export function ClassChip(props: ClassChipProps) {
  const label = classLabel(props.cls);
  return (
    <View
      testID={props.testID}
      accessibilityLabel={label}
      class="flex-row items-center gap-1 self-start rounded-(--radius-pill) bg-surface-3 px-2 py-0.5"
    >
      <Icon name={CLASS_ICON[props.cls]} size={12} color="fg-3" decorative />
      <Text class="text-[11.5px] font-medium text-foreground">{label}</Text>
    </View>
  );
}
