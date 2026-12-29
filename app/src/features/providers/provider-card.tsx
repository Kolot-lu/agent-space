import { Text, View } from "nsh";
import type { ProviderSetupStatus } from "../../generated";
import { Badge, Panel, ProviderLogo } from "../../ui";
import { setupBadge, setupCardBorderClass } from "./card-state";
import { ProviderCardBody, type ProviderCardBodyProps } from "./provider-card-body";
import { providerMeta } from "./provider-meta";

export type ProviderCardProps = {
  readonly status: ProviderSetupStatus;
  readonly displayName?: string;
  readonly models?: readonly string[];
  readonly comingSoon?: boolean;
  readonly busy?: boolean;
  readonly testID?: string;
} & Omit<ProviderCardBodyProps, "status" | "testID" | "models" | "busy">;

/**
 * Setup / coming-soon provider card (design `ProviderCard`, setup variant).
 * Coming-soon tiles omit the chip — the section header already says Coming soon.
 */
export function ProviderCard(props: ProviderCardProps) {
  const id = props.status.provider;
  const meta = providerMeta(id);
  const name = props.displayName ?? meta.displayName;
  const testID = props.testID ?? `provider-card-${id}`;
  const soon = props.comingSoon === true;
  const border = soon ? "border-border" : setupCardBorderClass(props.status.state);
  return (
    <Panel
      testID={testID}
      elevated
      class={[
        "p-3.5 gap-3",
        soon ? "opacity-70 h-full justify-start" : "",
        border,
      ].join(" ")}
      style={soon ? undefined : { minHeight: 300 }}
    >
      <View class="gap-1.5 items-start">
        <View class="flex-row items-start gap-2.5">
          <ProviderLogo
            provider={id}
            size={32}
            displayName={name}
            testID={`${testID}-logo`}
          />
          <Text class="flex-1 text-[14px] leading-[18px] font-semibold text-foreground">
            {name}
          </Text>
          <If when={!soon}>
            <View class="flex-none">
              <Badge
                status={setupBadge(props.status).status}
                label={setupBadge(props.status).label}
                testID={`${testID}-badge`}
              />
            </View>
          </If>
        </View>
        <If when={!soon && meta.blurb !== ""}>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">{meta.blurb}</Text>
        </If>
        <If when={soon}>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            {`Support for ${name} is planned.`}
          </Text>
        </If>
      </View>

      <If when={!soon}>
        <ProviderCardBody
          status={props.status}
          models={props.models}
          busy={props.busy === true || props.status.checking === true}
          onInstall={props.onInstall}
          onCancelInstall={props.onCancelInstall}
          onUseBinary={props.onUseBinary}
          onSignIn={props.onSignIn}
          onApiKey={props.onApiKey}
          onReopen={props.onReopen}
          onCancelSignIn={props.onCancelSignIn}
          onManage={props.onManage}
          repair={props.repair}
          settings={props.settings}
          writeClipboard={props.writeClipboard}
          testID={testID}
        />
      </If>
    </Panel>
  );
}
