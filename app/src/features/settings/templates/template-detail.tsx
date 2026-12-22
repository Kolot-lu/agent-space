import { Text, View } from "nsh";
import { Button, Chip, Panel, ProviderModelChip } from "../../../ui";
import type { TemplatesController } from "./controller";
import { isImported, originDetail, originLabel, providerLabel, ruleLines, toolChips } from "./model";

export type TemplateDetailProps = {
  readonly controller: TemplatesController;
  readonly onApply: (id: string, name: string) => void;
};

function Heading(props: { readonly text: string }) {
  return (
    <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">{props.text}</Text>
  );
}

/** Right-hand panel: what the selected template contains, with Apply and Remove. */
export function TemplateDetail(props: TemplateDetailProps) {
  const c = props.controller;
  return (
    <Panel testID="template-detail" class="w-[340px] max-w-full flex-none p-3.5 gap-3">
      <If when={c.selected() != null} else={<Text class="text-[13px] text-fg-3">Select a template.</Text>}>
        <View class="gap-1.5 items-start">
          <Chip label={originLabel(c.selected()!.origin)} />
          <Text testID="template-detail-name" class="text-[15px] leading-[20px] font-semibold text-foreground">
            {() => c.selected()?.name ?? ""}
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {() => c.selected()?.description ?? ""}
          </Text>
          <If when={c.selected() != null && isImported(c.selected()!)}>
            <Text class="text-[11.5px] leading-[15px] font-mono text-fg-3">
              {() => (c.selected() == null ? "" : originDetail(c.selected()!.origin))}
            </Text>
          </If>
        </View>
        <If when={c.detail() != null}>
          <View class="gap-1.5">
            <Heading text="Roles" />
            <Each of={c.detail()!.roles} key={(role) => role.name}>
              {(role) => (
                <View class="flex-row items-center gap-2">
                  <Text class="w-[92px] text-[12px] font-bold text-foreground">{role().name}</Text>
                  <ProviderModelChip
                    provider={role().provider}
                    displayName={providerLabel(role().provider)}
                    model={role().model}
                  />
                </View>
              )}
            </Each>
          </View>
          <View class="gap-1.5">
            <Heading text={`Rules · ${c.detail()!.rules.length}`} />
            <Each of={ruleLines(c.detail()!).shown} key={(line) => line}>
              {(line) => <Text class="text-[12px] leading-[16px] text-foreground">{`· ${line()}`}</Text>}
            </Each>
            <If when={ruleLines(c.detail()!).more > 0}>
              <Text class="text-[12px] text-fg-3">{`+ ${ruleLines(c.detail()!).more} more`}</Text>
            </If>
          </View>
          <View class="gap-1.5">
            <Heading text="MCP & skills" />
            <View class="flex-row flex-wrap gap-1">
              <Each of={toolChips(c.detail()!)} key={(chip) => chip}>
                {(chip) => <Chip label={chip()} />}
              </Each>
            </View>
          </View>
        </If>
        <Button
          label="Apply to project…"
          variant="primary"
          testID="template-apply"
          onPress={() => props.onApply(c.selected()!.id, c.selected()!.name)}
        />
        <If when={isImported(c.selected()!)}>
          <Button
            label="Remove"
            variant="dangerOutline"
            icon="trash"
            testID="template-remove"
            onPress={() => {
              void c.remove(c.selected()!.id);
            }}
          />
        </If>
      </If>
    </Panel>
  );
}
