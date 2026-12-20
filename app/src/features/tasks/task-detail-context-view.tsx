import { Scroll, Text, View, signal } from "nsh";
import type { Agent, PackSectionView, TaskContextView } from "../../generated";
import { Button, EmptyState, LoadingIndicator, Panel } from "../../ui";
import {
  contextIntro,
  droppedCopy,
  formatTokenCount,
  givenToCopy,
  itemKey,
  sectionHeading,
} from "./task-detail-context";
import { TaskDetailContextItem } from "./task-detail-context-item";

export type TaskDetailContextProps = {
  readonly loading: boolean;
  readonly liveLoading: boolean;
  readonly error: string | null;
  readonly view: TaskContextView | null;
  readonly missingSnapshot: boolean;
  readonly agents: readonly Agent[];
  readonly nowMs: number;
  readonly onShowNow: () => void;
  readonly onOpenRules: () => void;
};

const EMPTY = "This task has not been given to an agent yet.";

/**
 * Context at start tab: snapshot, live rebuild, empty and error states.
 */
export function TaskDetailContext(props: TaskDetailContextProps) {
  const expanded = signal<ReadonlySet<string>>(new Set());

  function toggle(key: string): void {
    expanded.update((current) => {
      const next = new Set(current);
      if (next.has(key)) {
        next.delete(key);
      } else {
        next.add(key);
      }
      return next;
    });
  }

  return (
    <Scroll
      testID="task-detail-context"
      class="flex-1 min-h-0"
      contentClass="gap-3.5 pb-4"
    >
      <If when={props.loading}>
        <LoadingIndicator
          label="Loading context"
          testID="task-context-loading"
        />
      </If>
      <If when={props.error != null && !props.loading}>
        <Text
          testID="task-context-load-error"
          class="text-[13px] text-destructive"
        >
          {props.error}
        </Text>
      </If>
      <If
        when={
          !props.loading &&
          props.error == null &&
          props.missingSnapshot &&
          props.view == null
        }
      >
        <EmptyState
          testID="task-context-empty"
          title={EMPTY}
          action={
            <Button
              testID="task-context-show-now"
              label="Show context now"
              size="sm"
              variant="primary"
              busy={props.liveLoading}
              disabled={props.liveLoading}
              onPress={props.onShowNow}
            />
          }
        />
      </If>
      <If when={!props.loading && props.error == null && props.view != null}>
        <ContextBody
          view={props.view as TaskContextView}
          agents={props.agents}
          nowMs={props.nowMs}
          expanded={expanded}
          onToggle={toggle}
          onOpenRules={props.onOpenRules}
        />
      </If>
    </Scroll>
  );
}

function ContextBody(props: {
  readonly view: TaskContextView;
  readonly agents: readonly Agent[];
  readonly nowMs: number;
  readonly expanded: { (): ReadonlySet<string> };
  readonly onToggle: (key: string) => void;
  readonly onOpenRules: () => void;
}) {
  const given = () => givenToCopy(props.view, props.agents, props.nowMs);
  return (
    <View class="gap-3.5">
      <Text
        testID="task-context-intro"
        class="text-[13px] leading-[18px] text-muted-foreground"
      >
        {contextIntro(props.view)}
      </Text>
      <If when={given() != null}>
        <Text
          testID="task-context-given"
          class="text-[12px] leading-[16px] text-muted-foreground"
        >
          {given()}
        </Text>
      </If>
      <Each of={props.view.sections} key={(section) => section.kind}>
        {(section) => (
          <ContextSection
            section={section()}
            expanded={props.expanded}
            onToggle={props.onToggle}
            onOpenRules={props.onOpenRules}
          />
        )}
      </Each>
      <If when={props.view.notes.length > 0}>
        <View testID="task-context-notes" class="gap-1.5">
          <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
            Notes
          </Text>
          <Each of={props.view.notes} key={(note) => note}>
            {(note) => (
              <Text class="text-[13px] leading-[18px] text-muted-foreground">
                {note()}
              </Text>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

function ContextSection(props: {
  readonly section: PackSectionView;
  readonly expanded: { (): ReadonlySet<string> };
  readonly onToggle: (key: string) => void;
  readonly onOpenRules: () => void;
}) {
  const dropped = () => droppedCopy(props.section.dropped);
  const isRules = props.section.kind === "rules";
  return (
    <View testID={`task-context-section-${props.section.kind}`} class="gap-1.5">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
          {sectionHeading(props.section.kind, props.section.items.length)}
        </Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground tabular-nums">
          {formatTokenCount(props.section.tokens)}
        </Text>
        <If when={isRules}>
          <Button
            testID="task-context-open-rules"
            label="Open Rules"
            size="sm"
            variant="link"
            onPress={props.onOpenRules}
          />
        </If>
      </View>
      <If when={dropped() != null}>
        <Text
          testID={`task-context-dropped-${props.section.kind}`}
          class="text-[12px] leading-[16px] text-muted-foreground"
        >
          {dropped()}
        </Text>
      </If>
      <Panel class="overflow-hidden">
        <Each
          of={props.section.items}
          key={(item, index) =>
            itemKey(props.section.kind, index, item.source)
          }
        >
          {(item, index) => {
            const key = itemKey(
              props.section.kind,
              index(),
              item().source,
            );
            return (
              <TaskDetailContextItem
                section={props.section.kind}
                index={index()}
                item={item()}
                expanded={() => props.expanded().has(key)}
                onToggle={() => props.onToggle(key)}
              />
            );
          }}
        </Each>
      </Panel>
    </View>
  );
}
