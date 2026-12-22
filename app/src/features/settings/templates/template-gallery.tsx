import { Text, View } from "nsh";
import { CardButton, Chip, EmptyState, Icon, SegmentedControl } from "../../../ui";
import type { TemplatesController } from "./controller";
import { TEMPLATE_TABS, countsLine, originLabel } from "./model";

export type TemplateGalleryProps = { readonly controller: TemplatesController };

/** All / Starter / Imported tabs over a two-column grid of template cards. */
export function TemplateGallery(props: TemplateGalleryProps) {
  const c = props.controller;
  return (
    <View class="flex-1 min-w-0 gap-3.5">
      <SegmentedControl
        testID="templates-tabs"
        accessibilityLabel="Template source"
        options={TEMPLATE_TABS}
        value={c.tab()}
        onChange={(value) => c.setTab(value)}
      />
      <If when={c.visible().length > 0} else={<NoTemplates tab={c.tab()} />}>
        <View testID="templates-grid" class="flex-row flex-wrap gap-2.5">
          <Each of={c.visible()} key={(item) => item.id}>
            {(item) => (
              <Card
                id={item().id}
                name={item().name}
                chip={originLabel(item().origin)}
                description={item().description}
                counts={countsLine(item().counts)}
                selected={c.selectedId() === item().id}
                onPress={() => c.select(item().id)}
              />
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

function NoTemplates(props: { readonly tab: string }) {
  return (
    <EmptyState
      testID="templates-empty"
      title={props.tab === "imported" ? "No imported templates yet" : "No templates"}
      description="Import one from a git repository or a file, or export the current project as a template."
    />
  );
}

type CardProps = {
  readonly id: string;
  readonly name: string;
  readonly chip: string;
  readonly description: string;
  readonly counts: string;
  readonly selected: boolean;
  readonly onPress: () => void;
};

function Card(props: CardProps) {
  return (
    <CardButton
      testID={`template-card-${props.id}`}
      accessibilityLabel={props.name}
      selected={props.selected}
      onPress={props.onPress}
      class="w-[49%] min-w-[220px] flex-none items-stretch"
    >
      <View class="flex-row items-center gap-1.5">
        <Icon name="layers" size={14} color="muted-foreground" decorative />
        <Text class="flex-1 text-[13px] font-bold text-foreground">{props.name}</Text>
        <Chip label={props.chip} />
      </View>
      <Text class="text-[12px] leading-[16px] text-muted-foreground">{props.description}</Text>
      <Text class="text-[12px] leading-[16px] text-fg-3">{props.counts}</Text>
    </CardButton>
  );
}
