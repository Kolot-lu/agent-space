import { Text, View } from "nsh";
import { Select } from "nsh/base";

export type SelectFieldOption = {
  readonly value: string;
  readonly label: string;
  readonly disabled?: boolean;
};

export type SelectFieldProps = {
  readonly label: string;
  readonly value: string | null;
  readonly options: readonly SelectFieldOption[];
  readonly onChange: (value: string) => void;
  readonly placeholder?: string;
  readonly disabled?: boolean;
  readonly testID?: string;
};

/**
 * Labeled select: hairline trigger, popup styled like the other controls.
 */
export function SelectField(props: SelectFieldProps) {
  function selectedTitle(): string {
    const match = props.options.find((option) => option.value === props.value);
    if (match != null) {
      return match.label;
    }
    return props.placeholder ?? "Choose";
  }
  function items() {
    return props.options.map((option) => ({
      value: option.value,
      title: option.label,
      disabled: option.disabled,
    }));
  }
  return (
    <View class="flex-1 min-w-0 gap-1">
      <Text class="text-[12px] leading-[16px] text-muted-foreground">{props.label}</Text>
      <Select
        items={items()}
        value={props.value}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        placeholder={props.placeholder ?? "Choose"}
        testID={props.testID}
        cover={false}
        offset={4}
        class="w-full"
        popupClass="rounded-(--radius) border border-border bg-popover p-1 shadow-sm transition-opacity duration-150 ease-out"
        popupStartingClass="opacity-0"
        popupEndingClass="opacity-0"
        itemClass="rounded-(--radius-sm) px-2 py-1.5 text-[13px] text-popover-foreground focus:bg-accent-soft"
        onChange={({ value }) => {
          if (value != null) {
            props.onChange(value);
          }
        }}
        renderItem={(item) => (
          <Text
            testID={props.testID != null ? `${props.testID}-option-${item.value}` : undefined}
            class="text-[13px] leading-[18px] text-popover-foreground"
          >
            {item.title}
          </Text>
        )}
        trigger={
          <View class="h-(--control-h) w-full flex-row items-center px-2.5 rounded-(--radius) border border-input bg-card hover:bg-surface-2">
            <Text class="flex-1 min-w-0 text-[13px] text-foreground truncate">
              {selectedTitle()}
            </Text>
            <Text class="text-[11px] text-fg-3">▾</Text>
          </View>
        }
      />
    </View>
  );
}
