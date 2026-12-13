import { Text, View } from "nsh";
import { ProviderLogo } from "./provider-logo";

export type ProviderModelChipProps = {
  readonly provider: string;
  readonly displayName: string;
  readonly model: string;
  readonly muted?: boolean;
  readonly testID?: string;
};

/**
 * Provider·model chip with a 16 px logo.
 */
export function ProviderModelChip(props: ProviderModelChipProps) {
  return (
    <View
      testID={props.testID}
      class={[
        "h-(--status-h) flex-row items-center gap-1.5 self-start px-1.5 rounded-[5px]",
        "border-[0.5px] border-border bg-surface-2",
        props.muted === true ? "opacity-70" : "",
      ].join(" ")}
    >
      <ProviderLogo provider={props.provider} size={16} displayName={props.displayName} />
      <Text class="text-[11.5px] leading-[14px] font-semibold text-foreground">
        {props.displayName}
      </Text>
      <Text class="text-[11.5px] leading-[14px] text-fg-2">{props.model}</Text>
    </View>
  );
}
