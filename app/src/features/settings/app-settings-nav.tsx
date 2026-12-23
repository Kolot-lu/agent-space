import { Text, View } from "nsh";
import { Button, type IconName } from "../../ui";

/** App-level settings sections that exist today. */
export type AppSettingsSection = "models" | "providers" | "stats" | "usage" | "resources" | "data" | "devices" | "preview" | "notifications" | "templates" | "diagnostics";

export type AppSettingsNavProps = {
  readonly section: AppSettingsSection;
  readonly onSelect: (section: AppSettingsSection) => void;
};

const SECTIONS: readonly {
  readonly id: AppSettingsSection;
  readonly label: string;
  readonly icon: IconName;
}[] = [
  { id: "models", label: "Models", icon: "grid" },
  { id: "providers", label: "Providers", icon: "refresh" },
  { id: "stats", label: "Model stats", icon: "kanban" },
  { id: "usage", label: "Usage & limits", icon: "activity" },
  { id: "templates", label: "Templates", icon: "layers" },
  { id: "resources", label: "Resources", icon: "cpu" },
  { id: "data", label: "Data", icon: "list" },
  { id: "devices", label: "Devices", icon: "cpu" },
  { id: "preview", label: "Preview", icon: "eye" },
  { id: "notifications", label: "Notifications", icon: "message" },
  { id: "diagnostics", label: "Diagnostics", icon: "doctor" },
];

/**
 * Left rail for app Settings (design Settings nav, existing sections only).
 */
export function AppSettingsNav(props: AppSettingsNavProps) {
  return (
    <View
      testID="app-settings-nav"
      accessibilityLabel="Settings sections"
      class="w-[210px] flex-none border-r border-border px-2.5 py-[18px] gap-0.5"
    >
      <Text class="px-2 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        App
      </Text>
      <Each of={SECTIONS} key={(s) => s.id}>
        {(section) => {
          const selected = () => props.section === section().id;
          return (
            <Button
              label={section().label}
              icon={section().icon}
              size="sm"
              variant={selected() ? "default" : "ghost"}
              testID={`app-settings-nav-${section().id}`}
              accessibilityLabel={section().label}
              onPress={() => props.onSelect(section().id)}
              class={[
                "justify-start w-full",
                selected() ? "bg-accent-soft" : "",
              ].join(" ")}
            />
          );
        }}
      </Each>
    </View>
  );
}
