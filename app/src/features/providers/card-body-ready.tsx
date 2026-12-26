import { Text, View } from "nsh";
import { Button, Icon } from "../../ui";

/** Most model chips on one card; the rest are summarised as "+N more". */
const MODEL_CHIP_LIMIT = 6;

export type ReadyBodyProps = {
  readonly account: string;
  readonly models: readonly string[];
  readonly onManage?: () => void;
  readonly testID: string;
};

/** Account line, optional version and model chips shared by both `ready` bodies. */
export function ReadySummary(props: {
  readonly account: string;
  readonly version?: string;
  readonly models: readonly string[];
  readonly testID: string;
  /** Show the "Available after setup" hint when no models are known. */
  readonly modelsHint: boolean;
}) {
  const count = props.models.length;
  const shown = props.models.slice(0, MODEL_CHIP_LIMIT);
  const more = count - shown.length;
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-1.5">
        <Icon name="check-circle" size={16} color="s-done" decorative />
        <Text class="flex-1 text-[13px] leading-[18px] font-semibold text-foreground">
          {props.account}
        </Text>
      </View>
      <If when={props.version != null}>
        <Text testID={`${props.testID}-version`} class="text-[12px] text-fg-3">
          {`Version ${props.version ?? ""}`}
        </Text>
      </If>
      <If when={count > 0 || props.modelsHint}>
        <View class="gap-1">
          <Text class="text-[12px] text-fg-3">{count > 0 ? `Models (${count})` : "Models"}</Text>
          <If when={count > 0}>
            <View class="flex-row flex-wrap gap-1">
              <Each of={[...shown]}>
                {(model) => (
                  <View class="px-2 h-6 rounded-(--radius-pill) bg-muted items-center justify-center">
                    <Text class="text-[11px] text-foreground">{model()}</Text>
                  </View>
                )}
              </Each>
              <If when={more > 0}>
                <Text class="text-[11px] text-fg-3 self-center">{`+${more} more`}</Text>
              </If>
            </View>
          </If>
          <If when={count === 0}>
            <Text class="text-[12px] text-muted-foreground">Available after setup</Text>
          </If>
        </View>
      </If>
    </View>
  );
}

/** `ready` card body: account, models, Manage. */
export function ReadyBody(props: ReadyBodyProps) {
  return (
    <View class="flex-1 gap-3 justify-between">
      <ReadySummary
        account={props.account}
        models={props.models}
        testID={props.testID}
        modelsHint
      />
      <Button
        label="Manage"
        testID={`${props.testID}-manage`}
        onPress={props.onManage}
        class="self-stretch"
      />
    </View>
  );
}
