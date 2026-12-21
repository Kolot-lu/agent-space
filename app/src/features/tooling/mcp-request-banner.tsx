import { Text, View } from "nsh";
import { Banner, Button } from "../../ui";
import type { PendingMcpRequest } from "./mcp-copy";
import type { McpController } from "./mcp-controller";

export type McpRequestBannerProps = {
  readonly request: PendingMcpRequest;
  readonly controller: McpController;
};

/** Coordinator request to add an MCP server, with Approve and Reject. */
export function McpRequestBanner(props: McpRequestBannerProps) {
  const request = props.request;
  return (
    <Banner
      tone="warn"
      icon="wrench"
      testID={`mcp-request-${request.changesetId}`}
      accessibilityLabel={`coordinator requests ${request.name}`}
      actions={
        <View class="flex-row items-center gap-1.5">
          <Button
            label="Approve"
            size="sm"
            variant="primary"
            testID={`mcp-request-${request.changesetId}-approve`}
            onPress={() => {
              void props.controller.approve(request.changesetId);
            }}
          />
          <Button
            label="Reject"
            size="sm"
            testID={`mcp-request-${request.changesetId}-reject`}
            onPress={() => {
              void props.controller.reject(request.changesetId);
            }}
          />
        </View>
      }
    >
      <Text class="text-[13px] leading-[18px] text-foreground">
        {`coordinator requests ${request.name} for roles ${request.roles} · ${request.reason}`}
      </Text>
    </Banner>
  );
}
