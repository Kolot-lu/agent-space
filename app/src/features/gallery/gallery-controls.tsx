import { Text, View } from "nsh";
import {
  Badge,
  Button,
  EmptyState,
  ICON_NAMES,
  Icon,
  IconButton,
  ListItem,
  LogView,
  Mark,
  Panel,
  ProgressBar,
  STATUS_KINDS,
  Tabs,
  TextInput,
  type LogLine,
} from "../../ui";
import { GallerySection } from "./gallery-section";

type StringSignal = { (): string; set(value: string): void };

export const SAMPLE_LOG: readonly LogLine[] = [
  { id: "1", text: "$ cargo test -p orders", dim: true },
  { id: "2", text: "running 12 tests" },
  { id: "3", text: "test orders::create ... ok" },
  { id: "4", text: "test result: ok. 12 passed; 0 failed" },
];

export function GalleryButtonSection() {
  return (
    <GallerySection title="Button">
      <View class="gap-3">
        <View class="flex-row flex-wrap gap-2 items-center">
          <Button label="Default" testID="gallery-btn-default" onPress={() => undefined} />
          <Button
            label="Primary"
            variant="primary"
            testID="gallery-btn-primary"
            onPress={() => undefined}
          />
          <Button label="Danger" variant="danger" testID="gallery-btn-danger" onPress={() => undefined} />
          <Button
            label="Danger outline"
            variant="dangerOutline"
            onPress={() => undefined}
          />
          <Button label="Ghost" variant="ghost" onPress={() => undefined} />
          <Button label="Small" size="sm" variant="primary" onPress={() => undefined} />
        </View>
        <View class="flex-row flex-wrap gap-2 items-center">
          <Button label="Default" disabled onPress={() => undefined} />
          <Button
            label="Primary"
            variant="primary"
            disabled
            testID="gallery-btn-primary-disabled"
            onPress={() => undefined}
          />
          <Button label="Danger" variant="danger" disabled onPress={() => undefined} />
          <Button label="Danger outline" variant="dangerOutline" disabled onPress={() => undefined} />
          <Button label="Ghost" variant="ghost" disabled onPress={() => undefined} />
        </View>
      </View>
    </GallerySection>
  );
}

export function GalleryMarkIconsSection() {
  return (
    <>
      <GallerySection title="Mark">
        <View class="flex-row flex-wrap gap-3 items-center">
          <Mark size={22} testID="gallery-mark" />
          <Mark size={16} />
        </View>
      </GallerySection>
      <GallerySection title="Icons">
        <View class="flex-row flex-wrap gap-2 items-center">
          <Each of={[...ICON_NAMES]}>
            {(name) => (
              <Icon
                name={name()}
                size={16}
                color="foreground"
                accessibilityLabel={name()}
                testID={`gallery-icon-${name()}`}
              />
            )}
          </Each>
        </View>
      </GallerySection>
      <GallerySection title="IconButton">
        <View class="flex-row flex-wrap gap-2 items-center">
          <IconButton accessibilityLabel="Add" icon="plus" onPress={() => undefined} />
          <IconButton
            accessibilityLabel="Close"
            icon="x"
            variant="ghost"
            onPress={() => undefined}
          />
          <IconButton
            accessibilityLabel="Kill"
            icon="kill"
            variant="dangerOutline"
            size="sm"
            onPress={() => undefined}
          />
          <IconButton accessibilityLabel="Disabled add" icon="plus" disabled />
        </View>
      </GallerySection>
      <GallerySection title="Badge (status)">
        <View class="flex-row flex-wrap gap-2 items-center">
          <Each of={[...STATUS_KINDS]}>
            {(kind) => <Badge status={kind()} testID={`gallery-badge-${kind()}`} />}
          </Each>
        </View>
      </GallerySection>
      <GallerySection title="Panel">
        <Panel class="p-3 gap-1" testID="gallery-panel">
          <Text class="text-[13px] font-semibold text-foreground">Panel</Text>
          <Text class="text-[12px] text-muted-foreground">
            Hairline border, radius-panel, card surface
          </Text>
        </Panel>
      </GallerySection>
      <GallerySection title="ProgressBar">
        <View class="gap-2 max-w-[320px]">
          <ProgressBar value={42} thick testID="gallery-progress" accessibilityLabel="Sample" />
          <ProgressBar value={88} tone="ok" />
        </View>
      </GallerySection>
    </>
  );
}

export function GalleryListTabsSection(props: {
  readonly selected: StringSignal;
  readonly tab: StringSignal;
}) {
  return (
    <>
      <GallerySection title="ListItem">
        <Panel>
          <ListItem
            title="backend"
            subtitle="Orders API · cargo test"
            selected={props.selected() === "backend"}
            onPress={() => props.selected.set("backend")}
            trailing={<Badge status="running" />}
          />
          <ListItem
            title="frontend"
            subtitle="Waiting for permission"
            selected={props.selected() === "frontend"}
            onPress={() => props.selected.set("frontend")}
            trailing={<Badge status="waiting" />}
          />
          <ListItem title="tests" subtitle="Paused" disabled trailing={<Badge status="paused" />} />
        </Panel>
      </GallerySection>
      <GallerySection title="Tabs">
        <Tabs
          testID="gallery-tabs"
          accessibilityLabel="Detail sections"
          value={props.tab()}
          onChange={(value) => props.tab.set(value)}
          items={[
            { value: "spec", label: "Spec" },
            { value: "context", label: "Context" },
            { value: "report", label: "Report" },
            { value: "review", label: "Review", disabled: true },
          ]}
        />
        <Text class="text-[13px] text-muted-foreground">Selected: {props.tab()}</Text>
      </GallerySection>
      <GallerySection title="LogView">
        <LogView testID="gallery-log" class="h-[120px]" lines={SAMPLE_LOG} />
      </GallerySection>
    </>
  );
}

export function GalleryInputEmptySection(props: {
  readonly draft: StringSignal;
}) {
  return (
    <>
      <GallerySection title="TextInput">
        <TextInput
          testID="gallery-input"
          value={props.draft()}
          onChange={(value) => props.draft.set(value)}
          placeholder="Project name"
          class="max-w-[320px]"
        />
        <TextInput
          placeholder="Disabled"
          disabled
          defaultValue="cannot edit"
          class="max-w-[320px]"
        />
      </GallerySection>
      <GallerySection title="EmptyState">
        <Panel class="h-[160px]">
          <EmptyState
            testID="gallery-empty"
            title="No projects yet"
            description="Create a project from a git folder to get started."
            action={<Button label="New project" variant="primary" onPress={() => undefined} />}
          />
        </Panel>
      </GallerySection>
    </>
  );
}
