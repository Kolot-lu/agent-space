import { Text } from "nsh";
import { Tab, Tabs as NshTabs } from "nsh/base";

export type TabItem = {
  readonly value: string;
  readonly label: string;
  readonly disabled?: boolean;
};

export type TabsProps = {
  readonly items: readonly TabItem[];
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly testID?: string;
  readonly class?: string;
  readonly accessibilityLabel?: string;
};

/**
 * Underline tabs (task detail / plan style) with a native sliding indicator.
 */
export function Tabs(props: TabsProps) {
  return (
    <NshTabs
      orientation="horizontal"
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      class={[
        "flex-row flex-wrap gap-1 border-b border-border",
        props.class ?? "",
      ].join(" ")}
      indicatorClass="bottom-0 h-0.5 bg-accent"
    >
      <Each of={props.items}>
        {(item) => (
          <Tab
            selected={props.value === item().value}
            disabled={item().disabled}
            onPress={() => props.onChange(item().value)}
            class="group px-2 pt-2 pb-1.5 -mb-px disabled:opacity-50"
          >
            <Text class="text-[13px] text-muted-foreground group-selected:text-foreground group-selected:font-medium">
              {item().label}
            </Text>
          </Tab>
        )}
      </Each>
    </NshTabs>
  );
}
