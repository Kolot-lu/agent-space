import { Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import { errorMessage, linkTasks, type DaemonClient } from "../../api";
import type { Task, TaskId, TaskLinkKind } from "../../generated";
import { Button, IconButton, SegmentedControl, TextInput } from "../../ui";
import { linkGroups, searchTasks, type LinkGroup, type LinkedTask } from "./task-link-model";
import { taskStatusLabel } from "./task-status-kind";

export type TaskLinksProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  /** The project's tasks: titles, links held by others and the search. */
  readonly tasks: readonly Task[];
  readonly onSelectTask?: (task: TaskId) => void;
};

const KINDS: readonly { readonly value: TaskLinkKind; readonly label: string }[] = [
  { value: "needs", label: "Needs" },
  { value: "with", label: "Together with" },
  { value: "follow_up_of", label: "Follow-up of" },
];

/** The task's links in both directions, with removing and adding them. */
export function TaskLinks(props: TaskLinksProps) {
  const adding = signal(false);
  const kind = signal<TaskLinkKind>("needs");
  const query = signal("");
  const busy = signal(false);
  const error = signal<string | null>(null);
  const groups = () => linkGroups(props.task, props.tasks);
  const found = () => searchTasks(props.tasks, props.task.id, query());

  async function send(link: Parameters<typeof linkTasks>[1]): Promise<boolean> {
    if (busy()) {
      return false;
    }
    busy.set(true);
    error.set(null);
    try {
      await linkTasks(props.client, link);
      return true;
    } catch (err) {
      error.set(errorMessage(err));
      return false;
    } finally {
      busy.set(false);
    }
  }

  async function add(other: TaskId): Promise<void> {
    if (await send({ task: props.task.id, other, kind: kind() })) {
      adding.set(false);
      query.set("");
    }
  }

  const title = (id: TaskId): string =>
    props.tasks.find((task) => task.id === id)?.title ?? id.slice(0, 8);

  return (
    <View testID="task-links" class="gap-1.5">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
          Links
        </Text>
        <Button
          label={adding() ? "Close" : "Add link"}
          size="sm"
          variant="ghost"
          testID="task-link-toggle"
          onPress={() => {
            adding.set(!adding());
            query.set("");
            error.set(null);
          }}
        />
      </View>
      <Each of={groups()} key={(group: LinkGroup) => group.id}>
        {(group) => (
          <View testID={`task-links-${group().id}`} class="gap-0.5">
            <Text class="text-[12px] text-fg-3">{group().title}</Text>
            <Each of={group().items} key={(item: LinkedTask) => item.other}>
              {(item) => (
                <View class="flex-row items-center gap-2">
                  <NshButton
                    testID={`task-link-open-${group().id}-${item().other}`}
                    accessibilityLabel={`Open ${title(item().other)}`}
                    onPress={() => props.onSelectTask?.(item().other)}
                    class="flex-1 min-w-0 rounded-(--radius) hover:bg-surface-2"
                  >
                    <Text class="text-[13px] leading-[18px] text-accent truncate">
                      {title(item().other)}
                    </Text>
                  </NshButton>
                  <IconButton
                    icon="x"
                    size="sm"
                    variant="ghost"
                    disabled={busy()}
                    accessibilityLabel={`Remove link to ${title(item().other)}`}
                    testID={`task-link-remove-${group().id}-${item().other}`}
                    onPress={() => void send({ ...item().remove, remove: true })}
                  />
                </View>
              )}
            </Each>
          </View>
        )}
      </Each>
      <If when={adding()}>
        <View testID="task-link-form" class="gap-1.5">
          <SegmentedControl
            testID="task-link-kind"
            accessibilityLabel="Kind of link"
            options={KINDS}
            value={kind()}
            onChange={(value) => kind.set(value)}
          />
          <TextInput
            testID="task-link-search"
            value={query()}
            onChange={(value) => query.set(value)}
            placeholder="Search by title or id"
            accessibilityLabel="Task to link"
          />
          <Each of={found()} key={(task: Task) => task.id}>
            {(task) => (
              <NshButton
                testID={`task-link-pick-${task().id}`}
                accessibilityLabel={`Link ${task().title}`}
                disabled={busy()}
                onPress={() => void add(task().id)}
                class="flex-row items-center gap-2 rounded-(--radius) px-1.5 py-1 hover:bg-surface-2"
              >
                <Text class="flex-1 min-w-0 text-[13px] text-foreground truncate">{task().title}</Text>
                <Text class="text-[11px] text-fg-3 flex-none">
                  {`${taskStatusLabel(task().status)} · ${task().id.slice(0, 8)}`}
                </Text>
              </NshButton>
            )}
          </Each>
          <If when={query().trim() !== "" && found().length === 0}>
            <Text class="text-[12px] text-fg-3">No task found.</Text>
          </If>
        </View>
      </If>
      <If when={error() != null}>
        <Text testID="task-link-error" class="text-[12px] leading-[16px] text-destructive">
          {error() ?? ""}
        </Text>
      </If>
    </View>
  );
}
