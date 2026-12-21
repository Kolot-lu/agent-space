import { Text, View } from "nsh";
import { Banner, Button, type IconName } from "../../ui";
import type { PendingMcpRequest } from "./mcp-copy";
import type { McpController } from "./mcp-controller";

export type ToolingRequestBannerProps = {
  readonly testID: string;
  readonly icon: IconName;
  readonly text: string;
  readonly label: string;
  readonly onApprove: () => void;
  readonly onReject: () => void;
};

export type McpRequestBannerProps = {
  readonly request: PendingMcpRequest;
  readonly controller: McpController;
};

/** Coordinator request with Approve and Reject. */
export function ToolingRequestBanner(props: ToolingRequestBannerProps) {
  return (
    <Banner
      tone="warn"
      icon={props.icon}
      testID={props.testID}
      accessibilityLabel={props.label}
      actions={
        <View class="flex-row items-center gap-1.5">
          <Button
            label="Approve"
            size="sm"
            variant="primary"
            testID={`${props.testID}-approve`}
            onPress={props.onApprove}
          />
          <Button
            label="Reject"
            size="sm"
            testID={`${props.testID}-reject`}
            onPress={props.onReject}
          />
        </View>
      }
    >
      <Text class="text-[13px] leading-[18px] text-foreground">{props.text}</Text>
    </Banner>
  );
}

/** Coordinator request to add an MCP server, with Approve and Reject. */
export function McpRequestBanner(props: McpRequestBannerProps) {
  const request = props.request;
  return (
    <ToolingRequestBanner
      testID={`mcp-request-${request.changesetId}`}
      icon="wrench"
      label={`coordinator requests ${request.name}`}
      text={`coordinator requests ${request.name} for roles ${request.roles} · ${request.reason}`}
      onApprove={() => {
        void props.controller.approve(request.changesetId);
      }}
      onReject={() => {
        void props.controller.reject(request.changesetId);
      }}
    />
  );
}
