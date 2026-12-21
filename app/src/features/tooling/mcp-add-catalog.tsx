import { Text, View } from "nsh";
import type { McpCatalogEntryDto } from "../../generated";
import { Button, Chip, Panel, TextInput } from "../../ui";
import type { McpController } from "./mcp-controller";

export type McpAddCatalogProps = {
  readonly controller: McpController;
};

/** Catalog cards. Required env values are asked in a password field. */
export function McpAddCatalog(props: McpAddCatalogProps) {
  const controller = props.controller;
  const added = (id: string) =>
    controller.rows().some((row) => row.id === id || row.name === id);
  return (
    <View
      testID="mcp-add-catalog"
      style={{
        display: "grid",
        gridTemplateColumns: "repeat(3, minmax(0, 1fr))",
        gap: 10,
      }}
    >
      <Each of={controller.catalog()} key={(entry: McpCatalogEntryDto) => entry.id}>
        {(entry) => (
          <Panel class="min-w-0 px-3 py-2.5 gap-2">
            <View class="flex-row items-center gap-2">
              <View class="flex-1 min-w-0">
                <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
                  {entry().name}
                </Text>
                <Text class="text-[12px] leading-[16px] text-muted-foreground">
                  {entry().description}
                </Text>
              </View>
              <If
                when={added(entry().id)}
                else={
                  <Button
                    label="Add"
                    size="sm"
                    testID={`mcp-catalog-${entry().id}-add`}
                    onPress={() => startAdd(controller, entry())}
                  />
                }
              >
                <Chip label="Added" testID={`mcp-catalog-${entry().id}-added`} />
              </If>
            </View>
            <If when={controller.catalogAsk() === entry().id}>
              <CatalogEnvForm controller={controller} entry={entry()} />
            </If>
          </Panel>
        )}
      </Each>
    </View>
  );
}

function startAdd(controller: McpController, entry: McpCatalogEntryDto): void {
  if (entry.required_env.length === 0) {
    void controller.addFromCatalog(entry.id);
    return;
  }
  controller.askCatalog(entry.id);
}

function CatalogEnvForm(props: {
  readonly controller: McpController;
  readonly entry: McpCatalogEntryDto;
}) {
  return (
    <View class="gap-2" testID={`mcp-catalog-${props.entry.id}-env`}>
      <Each of={props.entry.required_env} key={(name: string) => name}>
        {(name) => (
          <TextInput
            masked={true}
            value={props.controller.catalogEnv()[name()] ?? ""}
            placeholder={name()}
            accessibilityLabel={name()}
            testID={`mcp-catalog-${props.entry.id}-env-${name()}`}
            onChange={(value) => props.controller.setCatalogEnv(name(), value)}
          />
        )}
      </Each>
      <Button
        label="Add server"
        size="sm"
        variant="primary"
        testID={`mcp-catalog-${props.entry.id}-confirm`}
        onPress={() => {
          void props.controller.addFromCatalog(props.entry.id);
        }}
      />
    </View>
  );
}
