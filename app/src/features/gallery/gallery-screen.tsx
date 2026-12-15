import { Scroll, Text, View, signal, type JSX } from "nsh";
import { SAMPLE_CATALOG_PROVIDERS } from "../settings/sample-models";
import { ProviderCard, SAMPLE_SETUP_STATUSES } from "../providers";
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
  ProviderLogo,
  ProviderSelect,
  STATUS_KINDS,
  Tabs,
  TextInput,
  type LogLine,
} from "../../ui";

const GALLERY_CARD_STATES = [
  "not_installed",
  "installing",
  "found",
  "needs_sign_in",
  "signing_in",
  "ready",
  "problem",
] as const;

const SAMPLE_LOG: readonly LogLine[] = [
  { id: "1", text: "$ cargo test -p orders", dim: true },
  { id: "2", text: "running 12 tests" },
  { id: "3", text: "test orders::create ... ok" },
  { id: "4", text: "test result: ok. 12 passed; 0 failed" },
];

function Section(props: { title: string; children?: JSX.Element }) {
  return (
    <View class="gap-2">
      <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

/**
 * Primitive gallery for visual review. No daemon calls.
 */
export function GalleryScreen() {
  const tab = signal("spec");
  const draft = signal("shop-api");
  const selected = signal("backend");
  const provider = signal("claude");
  const selectOpen = signal(true);
  return (
    <View testID="gallery-root" class="flex-1 bg-background">
      <View class="px-4 pt-4 pb-2 border-b border-border gap-1">
        <Text testID="gallery-title" class="text-[20px] leading-[26px] font-semibold text-foreground">
          UI gallery
        </Text>
        <Text class="text-[13px] text-muted-foreground">
          Shared primitives from design tokens
        </Text>
      </View>
      <Scroll class="flex-1" contentClass="p-4 gap-6">
        <Section title="Button">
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
        </Section>

        <Section title="Providers">
          <View class="gap-3">
            <Each of={[...SAMPLE_CATALOG_PROVIDERS]}>
              {(row) => (
                <View class="flex-row items-center gap-3">
                  <Text class="w-[160px] text-[12px] text-muted-foreground truncate">
                    {row().display_name}
                  </Text>
                  <ProviderLogo provider={row().id} size={16} displayName={row().display_name} />
                  <ProviderLogo provider={row().id} size={20} displayName={row().display_name} />
                  <ProviderLogo provider={row().id} size={32} displayName={row().display_name} />
                </View>
              )}
            </Each>
            <View class="flex-row flex-wrap gap-4 items-start">
              <View class="w-[280px]">
                <ProviderSelect
                  label="Ready"
                  value="claude"
                  providers={SAMPLE_CATALOG_PROVIDERS}
                  onChange={() => undefined}
                  testID="gallery-provider-ready"
                />
              </View>
              <View class="w-[280px]">
                <ProviderSelect
                  label="Not set up"
                  value="cursor"
                  providers={SAMPLE_CATALOG_PROVIDERS}
                  isReady={() => false}
                  onChange={() => undefined}
                  testID="gallery-provider-not-set-up"
                />
              </View>
              <View class="w-[280px]">
                <ProviderSelect
                  label="Open"
                  value={provider()}
                  providers={SAMPLE_CATALOG_PROVIDERS}
                  open={selectOpen()}
                  onOpenChange={(open) => selectOpen.set(open)}
                  onChange={(id) => provider.set(id)}
                  testID="gallery-provider-open"
                />
              </View>
            </View>
          </View>
        </Section>

        <Section title="Mark">
          <View class="flex-row flex-wrap gap-3 items-center">
            <Mark size={22} testID="gallery-mark" />
            <Mark size={16} />
          </View>
        </Section>

        <Section title="Icons">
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
        </Section>

        <Section title="IconButton">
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
        </Section>

        <Section title="Badge (status)">
          <View class="flex-row flex-wrap gap-2 items-center">
            <Each of={[...STATUS_KINDS]}>
              {(kind) => <Badge status={kind()} testID={`gallery-badge-${kind()}`} />}
            </Each>
          </View>
        </Section>

        <Section title="Panel">
          <Panel class="p-3 gap-1" testID="gallery-panel">
            <Text class="text-[13px] font-semibold text-foreground">Panel</Text>
            <Text class="text-[12px] text-muted-foreground">
              Hairline border, radius-panel, card surface
            </Text>
          </Panel>
        </Section>

        <Section title="ProgressBar">
          <View class="gap-2 max-w-[320px]">
            <ProgressBar value={42} thick testID="gallery-progress" accessibilityLabel="Sample" />
            <ProgressBar value={88} tone="ok" />
          </View>
        </Section>

        <Section title="ProviderCard states">
          <View class="flex-row flex-wrap gap-3">
            <Each of={[...GALLERY_CARD_STATES]}>
              {(state) => (
                <View class="w-[300px]">
                  <ProviderCard
                    status={SAMPLE_SETUP_STATUSES[state()]!}
                    models={state() === "ready" ? ["opus", "sonnet"] : undefined}
                    testID={`gallery-card-${state()}`}
                    onInstall={() => undefined}
                    onCancelInstall={() => undefined}
                    onUseBinary={() => undefined}
                    onSignIn={() => undefined}
                    onApiKey={() => undefined}
                    onReopen={() => undefined}
                    onCancelSignIn={() => undefined}
                    onManage={() => undefined}
                    onFix={() => undefined}
                  />
                </View>
              )}
            </Each>
            <View class="w-[180px]">
              <ProviderCard
                status={{ provider: "codex", state: "not_installed", found: [] }}
                comingSoon
                testID="gallery-card-coming-soon"
              />
            </View>
          </View>
        </Section>

        <Section title="ListItem">
          <Panel>
            <ListItem
              title="backend"
              subtitle="Orders API · cargo test"
              selected={selected() === "backend"}
              onPress={() => selected.set("backend")}
              trailing={<Badge status="running" />}
            />
            <ListItem
              title="frontend"
              subtitle="Waiting for permission"
              selected={selected() === "frontend"}
              onPress={() => selected.set("frontend")}
              trailing={<Badge status="waiting" />}
            />
            <ListItem title="tests" subtitle="Paused" disabled trailing={<Badge status="paused" />} />
          </Panel>
        </Section>

        <Section title="Tabs">
          <Tabs
            testID="gallery-tabs"
            accessibilityLabel="Detail sections"
            value={tab()}
            onChange={(value) => tab.set(value)}
            items={[
              { value: "spec", label: "Spec" },
              { value: "context", label: "Context" },
              { value: "report", label: "Report" },
              { value: "review", label: "Review", disabled: true },
            ]}
          />
          <Text class="text-[13px] text-muted-foreground">Selected: {tab()}</Text>
        </Section>

        <Section title="LogView">
          <LogView testID="gallery-log" class="h-[120px]" lines={SAMPLE_LOG} />
        </Section>

        <Section title="TextInput">
          <TextInput
            testID="gallery-input"
            value={draft()}
            onChange={(value) => draft.set(value)}
            placeholder="Project name"
            class="max-w-[320px]"
          />
          <TextInput
            placeholder="Disabled"
            disabled
            defaultValue="cannot edit"
            class="max-w-[320px]"
          />
        </Section>

        <Section title="EmptyState">
          <Panel class="h-[160px]">
            <EmptyState
              testID="gallery-empty"
              title="No projects yet"
              description="Create a project from a git folder to get started."
              action={<Button label="New project" variant="primary" onPress={() => undefined} />}
            />
          </Panel>
        </Section>
      </Scroll>
    </View>
  );
}
