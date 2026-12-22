import { Text, View } from "nsh";
import { Button, Icon } from "../../ui";
import type { SecretGrantRequest, SecretsController } from "./secrets-controller";

/** Permission-request strip: Allow once / Grant to role / Deny. */
export function SecretsRequest(props: {
  readonly controller: SecretsController;
}) {
  const controller = props.controller;
  return (
    <View class="gap-2">
      <Each of={controller.requests()} key={(row) => `${row.changesetId}:${row.index}`}>
        {(row) => <RequestRow request={row()} controller={controller} />}
      </Each>
      <If when={controller.requestResult()}>
        {(message) => (
          <Text
            testID="secrets-request-result"
            class="text-[12px] leading-[16px] text-s-done"
          >
            {message()}
          </Text>
        )}
      </If>
    </View>
  );
}

function RequestRow(props: {
  readonly request: SecretGrantRequest;
  readonly controller: SecretsController;
}) {
  const request = props.request;
  return (
    <View
      testID={`secrets-request-${request.name}`}
      class="flex-row items-center gap-2.5 flex-wrap px-3 py-2 rounded-(--radius) bg-s-wait-bg border border-s-wait"
      accessibilityLabel={`${request.agentName} wants to use ${request.name}`}
    >
      <Icon name="key" size={16} color="s-wait" decorative />
      <View class="flex-1 min-w-[240px] gap-0.5">
        <Text class="text-[13px] leading-[18px] text-foreground">
          {`${request.agentName} wants to use ${request.name} (not granted to role ${request.agentRole})`}
        </Text>
        <If when={request.reason !== ""}>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {request.reason}
          </Text>
        </If>
      </View>
      <Button
        label="Allow once"
        size="sm"
        variant="primary"
        testID={`secrets-allow-once-${request.name}`}
        onPress={() => {
          void props.controller.allowOnce(request);
        }}
      />
      <Button
        label="Grant to role"
        size="sm"
        testID={`secrets-grant-role-${request.name}`}
        onPress={() => {
          void props.controller.grantRole(request);
        }}
      />
      <Button
        label="Deny"
        size="sm"
        variant="dangerOutline"
        testID={`secrets-deny-${request.name}`}
        onPress={() => {
          void props.controller.deny(request);
        }}
      />
    </View>
  );
}
