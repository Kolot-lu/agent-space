import { Text, View } from "nsh";
import { Button, Icon } from "../../ui";

export type ReadyBodyProps = {
  readonly account: string;
  readonly models: readonly string[];
  readonly onManage?: () => void;
  readonly testID: string;
};

/** `ready` card body: account, models, Manage. */
export function ReadyBody(props: ReadyBodyProps) {
  const count = props.models.length;
  return (
    <View class="flex-1 gap-3 justify-between">
      <View class="gap-2">
        <View class="flex-row items-center gap-1.5">
          <Icon name="check-circle" size={16} color="s-done" decorative />
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            {props.account}
          </Text>
        </View>
        <View class="gap-1">
          <Text class="text-[12px] text-fg-3">
            {count > 0 ? `Models (${count})` : "Models"}
          </Text>
          <If when={count > 0}>
            <View class="flex-row flex-wrap gap-1">
              <Each of={[...props.models]}>
                {(model) => (
                  <View class="px-2 h-6 rounded-(--radius-pill) bg-muted items-center justify-center">
                    <Text class="text-[11px] text-foreground">{model()}</Text>
                  </View>
                )}
              </Each>
            </View>
          </If>
          <If when={count === 0}>
            <Text class="text-[12px] text-muted-foreground">Available after setup</Text>
          </If>
        </View>
      </View>
      <Button
        label="Manage"
        testID={`${props.testID}-manage`}
        onPress={props.onManage}
        class="self-stretch"
      />
    </View>
  );
}
