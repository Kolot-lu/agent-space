import { Text, View } from "nsh";
import { Button } from "../../ui";

/** Sections available in project settings today. */
export type ProjectSettingsSection =
  | "general"
  | "agents"
  | "storage"
  | "autonomy";

export type ProjectSettingsNavProps = {
  readonly section: ProjectSettingsSection;
  readonly onSelect: (section: ProjectSettingsSection) => void;
  readonly projectName: string;
};

/**
 * Left rail for project settings (design Settings nav, project section only).
 */
export function ProjectSettingsNav(props: ProjectSettingsNavProps) {
  const generalSelected = () => props.section === "general";
  const agentsSelected = () => props.section === "agents";
  const storageSelected = () => props.section === "storage";
  const autonomySelected = () => props.section === "autonomy";
  return (
    <View
      testID="project-settings-nav"
      accessibilityLabel="Project settings sections"
      class="w-[210px] flex-none border-r border-border px-2.5 py-[18px] gap-0.5"
    >
      <Text class="px-2 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        {`Project · ${props.projectName}`}
      </Text>
      <Button
        label="General"
        icon="sliders"
        size="sm"
        variant={generalSelected() ? "default" : "ghost"}
        testID="project-settings-nav-general"
        accessibilityLabel="General"
        onPress={() => props.onSelect("general")}
        class={[
          "justify-start w-full",
          generalSelected() ? "bg-accent-soft" : "",
        ].join(" ")}
      />
      <Button
        label="Agents & roles"
        icon="kanban"
        size="sm"
        variant={agentsSelected() ? "default" : "ghost"}
        testID="project-settings-nav-agents"
        accessibilityLabel="Agents & roles"
        onPress={() => props.onSelect("agents")}
        class={[
          "justify-start w-full",
          agentsSelected() ? "bg-accent-soft" : "",
        ].join(" ")}
      />
      <Button
        label="Storage"
        icon="database"
        size="sm"
        variant={storageSelected() ? "default" : "ghost"}
        testID="project-settings-nav-storage"
        accessibilityLabel="Storage"
        onPress={() => props.onSelect("storage")}
        class={[
          "justify-start w-full",
          storageSelected() ? "bg-accent-soft" : "",
        ].join(" ")}
      />
      <Button
        label="Autonomy"
        icon="sliders"
        size="sm"
        variant={autonomySelected() ? "default" : "ghost"}
        testID="project-settings-nav-autonomy"
        accessibilityLabel="Autonomy"
        onPress={() => props.onSelect("autonomy")}
        class={[
          "justify-start w-full",
          autonomySelected() ? "bg-accent-soft" : "",
        ].join(" ")}
      />
    </View>
  );
}
