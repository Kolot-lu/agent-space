import { Text, View } from "nsh";
import { Banner, Button, TextInput } from "../../ui";
import type { McpController } from "./mcp-controller";

export type McpAddJsonProps = {
  readonly controller: McpController;
};

/** Paste MCP JSON, then show which keys moved to the vault. */
export function McpAddJson(props: McpAddJsonProps) {
  const controller = props.controller;
  return (
    <View testID="mcp-add-json" class="gap-2">
      <Text class="text-[12px] leading-[16px] text-muted-foreground">
        Server config (Claude Desktop / Cursor format)
      </Text>
      <TextInput
        multiline={true}
        value={controller.jsonText()}
        accessibilityLabel="Server config"
        testID="mcp-json-input"
        class="min-h-[140px] font-mono"
        onChange={controller.setJsonText}
      />
      <View class="flex-row items-center gap-2">
        <Button
          label="Add server"
          variant="primary"
          testID="mcp-json-add"
          onPress={() => {
            void controller.addFromJson();
          }}
        />
        <Text class="text-[12px] text-muted-foreground">
          Assign roles after adding.
        </Text>
      </View>
      <If when={controller.jsonMoved()}>
        {(line) => (
          <Banner tone="success" testID="mcp-json-moved">
            <Text class="text-[13px] leading-[18px] text-foreground">
              {line()}
            </Text>
          </Banner>
        )}
      </If>
      <If when={controller.jsonError()}>
        {(message) => (
          <Banner tone="fail" testID="mcp-json-error">
            <Text class="text-[13px] leading-[18px] text-foreground">
              {message()}
            </Text>
          </Banner>
        )}
      </If>
    </View>
  );
}
