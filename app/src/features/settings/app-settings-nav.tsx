import { Text, View } from "nsh";
import { Button } from "../../ui";

/** App-level settings sections that exist today. */
export type AppSettingsSection = "models" | "resources";

export type AppSettingsNavProps = {
  readonly section: AppSettingsSection;
  readonly onSelect: (section: AppSettingsSection) => void;
};

/**
 * Left rail for app Settings (design Settings nav, existing sections only).
 */
export function AppSettingsNav(props: AppSettingsNavProps) {
  const modelsSelected = () => props.section === "models";
  const resourcesSelected = () => props.section === "resources";
  return (
    <View
      testID="app-settings-nav"
      accessibilityLabel="Settings sections"
      class="w-[210px] flex-none border-r border-border px-2.5 py-[18px] gap-0.5"
    >
      <Text class="px-2 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        App
      </Text>
      <Button
        label="Models"
        icon="grid"
        size="sm"
        variant={modelsSelected() ? "default" : "ghost"}
        testID="app-settings-nav-models"
        accessibilityLabel="Models"
        onPress={() => props.onSelect("models")}
        class={[
          "justify-start w-full",
          modelsSelected() ? "bg-accent-soft" : "",
        ].join(" ")}
      />
      <Button
        label="Resources"
        icon="cpu"
        size="sm"
        variant={resourcesSelected() ? "default" : "ghost"}
        testID="app-settings-nav-resources"
        accessibilityLabel="Resources"
        onPress={() => props.onSelect("resources")}
        class={[
          "justify-start w-full",
          resourcesSelected() ? "bg-accent-soft" : "",
        ].join(" ")}
      />
    </View>
  );
}
