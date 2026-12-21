import { Text, View } from "nsh";
import { Badge, Button } from "../../ui";

/** Sections available in project settings today. */
export type ProjectSettingsSection =
  | "general"
  | "agents"
  | "mcp"
  | "skills"
  | "storage"
  | "autonomy"
  | "history";

export type ProjectSettingsNavProps = {
  readonly section: ProjectSettingsSection;
  readonly onSelect: (section: ProjectSettingsSection) => void;
  readonly projectName: string;
  /** Pending change items; the history badge is hidden at zero. */
  readonly pendingCount?: number;
};

/**
 * Left rail for project settings (design Settings nav, project section only).
 */
export function ProjectSettingsNav(props: ProjectSettingsNavProps) {
  const generalSelected = () => props.section === "general";
  const agentsSelected = () => props.section === "agents";
  const mcpSelected = () => props.section === "mcp";
  const skillsSelected = () => props.section === "skills";
  const storageSelected = () => props.section === "storage";
  const autonomySelected = () => props.section === "autonomy";
  const historySelected = () => props.section === "history";
  const pending = () => props.pendingCount ?? 0;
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
        label="MCP servers"
        icon="wrench"
        size="sm"
        variant={mcpSelected() ? "default" : "ghost"}
        testID="project-settings-nav-mcp"
        accessibilityLabel="MCP servers"
        onPress={() => props.onSelect("mcp")}
        class={[
          "justify-start w-full",
          mcpSelected() ? "bg-accent-soft" : "",
        ].join(" ")}
      />
      <Button
        label="Skills"
        icon="book"
        size="sm"
        variant={skillsSelected() ? "default" : "ghost"}
        testID="project-settings-nav-skills"
        accessibilityLabel="Skills"
        onPress={() => props.onSelect("skills")}
        class={[
          "justify-start w-full",
          skillsSelected() ? "bg-accent-soft" : "",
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
      <View class="flex-row items-center gap-1">
        <Button
          label="Change history"
          icon="history"
          size="sm"
          variant={historySelected() ? "default" : "ghost"}
          testID="project-settings-nav-history"
          accessibilityLabel={
            pending() > 0
              ? `Change history, ${pending()} pending`
              : "Change history"
          }
          onPress={() => props.onSelect("history")}
          class={[
            "justify-start flex-1 min-w-0",
            historySelected() ? "bg-accent-soft" : "",
          ].join(" ")}
        />
        <If when={pending() > 0}>
          <Badge
            status="waiting"
            label={String(pending())}
            testID="project-settings-nav-history-badge"
          />
        </If>
      </View>
    </View>
  );
}
