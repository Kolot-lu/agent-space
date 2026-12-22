import type { JSX } from "nsh";
import { Scroll, Text, View } from "nsh";
import type { NodeDetail, PlanPath, ProjectRepo } from "../../generated";
import { Chip, IconButton, StatusPill } from "../../ui";
import { formatRelativeTime } from "../storage/format";
import { planStatusKind, planStatusLabel } from "./plan-status";

export type NodePanelProps = {
  readonly detail: NodeDetail | null;
  readonly nowMs: number;
  readonly onClose: () => void;
  readonly repos?: readonly ProjectRepo[];
};

/**
 * Path label matching `format_repo_path`: prefix only when the project has 2+ repos.
 */
export function formatNodePath(
  item: PlanPath,
  repos: readonly ProjectRepo[],
): string {
  if (repos.length <= 1 || item.repo == null) {
    return item.path;
  }
  const repo = repos.find((entry) => entry.id === item.repo);
  if (repo == null) {
    return item.path;
  }
  return `${repo.name}:${item.path}`;
}

/** Repo chip for a plan node when the project has several repositories. */
export function planRepoChip(
  detail: NodeDetail,
  repos: readonly ProjectRepo[],
): string | null {
  if (repos.length <= 1 || detail.view.node.repo == null) {
    return null;
  }
  return repos.find((repo) => repo.id === detail.view.node.repo)?.name ?? null;
}

/**
 * Right-hand inspector for the selected plan node.
 */
export function NodePanel(props: NodePanelProps) {
  const detail = () => props.detail;
  return (
    <View
      testID="plan-node-panel"
      accessibilityLabel="Plan node inspector"
      class="w-[320px] flex-none self-stretch flex-col border-l border-border bg-surface"
    >
      <If when={detail() != null}>
        <View class="flex-row items-start px-4 pt-4 gap-2">
          <View class="flex-1 min-w-0 gap-1.5">
            <Text
              testID="plan-node-path"
              class="text-[12px] leading-[16px] text-fg-3"
            >
              {breadcrumb(detail()!)}
            </Text>
            <Text
              testID="plan-node-title"
              class="text-[20px] leading-[26px] font-semibold text-foreground"
            >
              {detail()!.view.node.title}
            </Text>
          </View>
          <IconButton
            icon="x"
            size="sm"
            variant="ghost"
            accessibilityLabel="Close node panel"
            testID="plan-node-close"
            onPress={props.onClose}
          />
        </View>
        <Scroll class="flex-1 min-h-0 px-4 pb-4">
          <View class="gap-4 pt-3">
            <View class="flex-row flex-wrap items-center gap-1.5">
              <If when={planRepoChip(detail()!, props.repos ?? [])}>
                {(name) => (
                  <Chip
                    label={name()}
                    icon="branch"
                    testID="plan-node-repo-chip"
                  />
                )}
              </If>
              <StatusPill
                kind={planStatusKind(detail()!.view.progress.status)}
                label={planStatusLabel(detail()!.view.progress.status)}
              />
              <If when={(detail()!.view.roles[0] ?? "") !== ""}>
                <Chip label={detail()!.view.roles[0] ?? ""} />
              </If>
              <Chip
                label={`${Math.round(detail()!.view.progress.percent)}% done`}
              />
            </View>
            <If when={detail()!.view.node.description !== ""}>
              <Text class="text-[13px] leading-[18px] text-foreground">
                {detail()!.view.node.description}
              </Text>
            </If>
            <If when={detail()!.view.node.stack.length > 0}>
              <PanelSection title="Stack">
                <View class="flex-row flex-wrap gap-1">
                  <Each of={detail()!.view.node.stack}>
                    {(item) => <Chip label={item()} />}
                  </Each>
                </View>
              </PanelSection>
            </If>
            <If when={detail()!.tasks.length > 0}>
              <PanelSection title="Linked tasks">
                <Each of={detail()!.tasks}>
                  {(task) => (
                    <View class="flex-row items-center gap-2 py-0.5">
                      <Text class="flex-1 text-[13px] text-foreground">
                        {task().title}
                      </Text>
                      <Text class="text-[12px] text-muted-foreground">
                        {task().role}
                      </Text>
                    </View>
                  )}
                </Each>
              </PanelSection>
            </If>
            <If when={detail()!.decisions.length > 0}>
              <PanelSection title="Decisions">
                <Each of={detail()!.decisions}>
                  {(item) => (
                    <Text class="text-[13px] text-accent">
                      {item().title !== "" ? item().title : item().id}
                    </Text>
                  )}
                </Each>
              </PanelSection>
            </If>
            <If when={detail()!.view.node.paths.length > 0}>
              <PanelSection title="Code paths">
                <Each of={detail()!.view.node.paths}>
                  {(item) => (
                    <Text class="font-mono text-[12px] text-foreground">
                      {formatNodePath(item(), props.repos ?? [])}
                    </Text>
                  )}
                </Each>
              </PanelSection>
            </If>
            <PanelSection title="History">
              <Text class="text-[12px] text-muted-foreground">
                {`Created ${formatRelativeTime(detail()!.view.node.created_at, props.nowMs)}`}
              </Text>
              <Text class="text-[12px] text-muted-foreground">
                {`Updated ${formatRelativeTime(detail()!.view.node.updated_at, props.nowMs)}`}
              </Text>
            </PanelSection>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

function PanelSection(props: {
  readonly title: string;
  readonly children?: JSX.Element;
}) {
  return (
    <View class="gap-1.5">
      <Text class="text-[11px] leading-[14px] font-semibold text-muted-foreground">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

function breadcrumb(detail: NodeDetail): string {
  if (detail.breadcrumb.length === 0) {
    return "Product";
  }
  return detail.breadcrumb.map((crumb) => crumb.title).join(" › ");
}
