import { colorScheme, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { IconColor } from "../../../generated";
import { ICON_COLOR_TINTS } from "../../../ui";

const COLORS: readonly IconColor[] = [
  "gray",
  "red",
  "orange",
  "amber",
  "green",
  "teal",
  "blue",
  "indigo",
  "purple",
  "pink",
];

export type IconColorSwatchesProps = {
  readonly value: IconColor;
  readonly onChange: (color: IconColor) => void;
};

/**
 * Ten protocol {@link IconColor} swatches from the shared tint table.
 */
export function IconColorSwatches(props: IconColorSwatchesProps) {
  const scheme = () => (colorScheme() === "dark" ? "dark" : "light");
  return (
    <View
      testID="project-general-color-swatches"
      accessibilityLabel="Background color"
      class="flex-row gap-2 items-center flex-wrap"
    >
      <Each of={COLORS}>
        {(color) => {
          const selected = () => props.value === color();
          const tint = () => ICON_COLOR_TINTS[color()][scheme()];
          return (
            <NshButton
              testID={`project-general-color-${color()}`}
              accessibilityLabel={color()}
              selected={selected()}
              onPress={() => props.onChange(color())}
              class={[
                "w-[22px] h-[22px] rounded-full p-0 border-[0.5px] border-line-2",
                "hover:opacity-90 active:opacity-80",
                "selected:outline selected:outline-2 selected:outline-offset-2 selected:outline-accent",
              ].join(" ")}
              style={{ backgroundColor: tint() }}
            />
          );
        }}
      </Each>
    </View>
  );
}
