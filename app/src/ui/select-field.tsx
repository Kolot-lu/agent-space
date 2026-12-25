import { Text, View } from "nsh";
import { Select } from "nsh/base";

export type SelectFieldOption = {
  readonly value: string;
  readonly label: string;
  /** Muted second line (e.g. model parameters when titles collide). */
  readonly detail?: string;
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
  /** Keep the label for assistive tech only (compact cells such as a matrix). */
  readonly hideLabel?: boolean;
};

/**
 * Labeled select: hairline trigger, popup styled like the other controls.
 * Popup caps at 360 px and scrolls inside (design ProviderSelect / Select).
 */
export function SelectField(props: SelectFieldProps) {
  function selectedTitle(): string {
    const match = props.options.find((option) => option.value === props.value);
    if (match != null) {
      if (match.detail != null && match.detail !== "") {
        return `${match.label} · ${match.detail}`;
      }
      return match.label;
    }
    return props.placeholder ?? "Choose";
  }

  function detailOf(value: string): string | undefined {
    return props.options.find((option) => option.value === value)?.detail;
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
      <If when={props.hideLabel !== true}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">{props.label}</Text>
      </If>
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
        popupClass="max-h-[360px] rounded-(--radius) border border-border bg-popover p-1 shadow-sm transition-opacity duration-150 ease-out"
        popupStartingClass="opacity-0"
        popupEndingClass="opacity-0"
        itemClass="rounded-(--radius-sm) px-2 py-1.5 text-[13px] text-popover-foreground focus:bg-accent-soft"
        onChange={({ value }) => {
          if (value != null) {
            props.onChange(value);
          }
        }}
        renderItem={(item) => {
          const detail = detailOf(item.value);
          return (
            <View
              testID={props.testID != null ? `${props.testID}-option-${item.value}` : undefined}
              class="gap-0.5"
            >
              <Text class="text-[13px] leading-[18px] text-popover-foreground">{item.title}</Text>
              <If when={detail != null && detail !== ""}>
                <Text class="text-[11px] leading-[14px] text-fg-3">{detail}</Text>
              </If>
            </View>
          );
        }}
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
