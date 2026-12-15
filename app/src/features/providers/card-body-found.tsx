import { Text, View } from "nsh";
import type { ProviderSetupStatus } from "../../generated";
import { Button } from "../../ui";
import { formatAccountLabel } from "./card-state";

export type FoundBodyProps = {
  readonly name: string;
  readonly status: ProviderSetupStatus;
  readonly busy: boolean;
  readonly onUse?: (path: string) => void;
  readonly onInstall?: () => void;
  readonly testID: string;
};

/** `found` card body: Use it / pick among binaries / install fresh. */
export function FoundBody(props: FoundBodyProps) {
  const path = props.status.binary?.path ?? props.status.found[0]?.path ?? "";
  const account = formatAccountLabel(props.status.account);
  const version = props.status.version ?? "unknown";
  return (
    <View class="flex-1 gap-3 justify-between">
      <View class="gap-1.5">
        <Text class="text-[13px] leading-[18px] text-foreground">
          {`We found ${props.name} already installed · version ${version}, signed in as ${account}`}
        </Text>
        <Text class="text-[12px] leading-[16px] font-mono text-fg-3">{path}</Text>
        <If when={props.status.found.length > 1}>
          <View class="gap-1">
            <Each of={props.status.found}>
              {(binary) => (
                <Button
                  label={`Use ${binary().path}`}
                  size="sm"
                  testID={`${props.testID}-use-${binary().path}`}
                  onPress={() => props.onUse?.(binary().path)}
                  disabled={props.busy}
                  class="self-stretch"
                />
              )}
            </Each>
          </View>
        </If>
      </View>
      <View class="gap-1.5">
        <If when={props.status.found.length <= 1}>
          <Button
            label="Use it"
            variant="primary"
            testID={`${props.testID}-use`}
            onPress={() => {
              if (path !== "") {
                props.onUse?.(path);
              }
            }}
            disabled={props.busy || path === ""}
            busy={props.busy}
            class="self-stretch"
          />
        </If>
        <Button
          label="Install a fresh copy instead"
          variant="ghost"
          size="sm"
          testID={`${props.testID}-reinstall`}
          onPress={props.onInstall}
          disabled={props.busy}
          class="self-center"
        />
      </View>
    </View>
  );
}
