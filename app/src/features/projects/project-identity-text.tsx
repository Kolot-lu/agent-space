import { Text, View } from "nsh";
import type { Project } from "../../generated";
import { Badge, Chip, displayProjectPath } from "../../ui";
import type { ProjectDevice } from "./project-types";

export type ProjectNameBadgeProps = {
  readonly project: Project;
  readonly selected: boolean;
  readonly testID: string;
  readonly class?: string;
};

/**
 * Project name with an optional Open badge when selected.
 */
export function ProjectNameBadge(props: ProjectNameBadgeProps) {
  return (
    <View class="flex-row items-center gap-1.5 min-w-0">
      <Text testID={props.testID} class={props.class}>
        {props.project.name}
      </Text>
      <If when={props.selected}>
        <Badge status="running" label="Open" />
      </If>
    </View>
  );
}

/**
 * Mono truncated project root path (`~/…` when under the home directory).
 */
export function ProjectPathText(props: { readonly root: string; readonly device?: ProjectDevice }) {
  return (
    <Text class="text-[12px] leading-[16px] font-mono text-fg-3 truncate">
      {displayProjectPath(props.root, props.device?.remote === true ? props.device.name : undefined)}
    </Text>
  );
}

/** Small "where does it live" chip shown in the all-devices views. */
export function ProjectDeviceChip(props: { readonly device?: ProjectDevice; readonly testID: string }) {
  return (
    <If when={props.device != null}>
      <Chip
        testID={props.testID}
        label={props.device?.name ?? ""}
        icon={props.device?.online === false ? "moon" : "cpu"}
        accessibilityLabel={`On device ${props.device?.name ?? ""}${props.device?.online === false ? ", offline" : ""}`}
      />
    </If>
  );
}
