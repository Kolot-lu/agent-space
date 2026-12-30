import { Scroll, Text, View, cleanup, effect, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, AgentId, CommandRun, Project, TaskId } from "../../generated";
import { Button, EmptyState, LoadingIndicator } from "../../ui";
import { DeviceHeader } from "./device-header";
import { FinishedSection } from "./finished-section";
import { KillSheet } from "./kill-sheet";
import { QueuedSection } from "./queued-section";
import { RunningSection } from "./running-section";
import { formatArgv } from "./format";
import { describeRun, tildeHome } from "./who";
import {
  createCommandsStore,
  type CommandsStore,
} from "./store";

export type CommandsScreenProps = {
  readonly client: DaemonClient | null;
  readonly projects?: readonly Project[] | null;
  /** Agents to name runs by; defaults to the ones the store read. */
  readonly agents?: readonly Agent[] | null;
  /** Opens an agent of a project (the workspace shows it). */
  readonly onOpenAgent?: (agent: AgentId, project: CommandRun["project"]) => void;
  /** Opens a task of a project. */
  readonly onOpenTask?: (task: TaskId, project: CommandRun["project"]) => void;
  /** Injected store for screenshot / unit harnesses. */
  readonly store?: CommandsStore;
  readonly deviceName?: string;
  readonly deviceMeta?: string;
};

/**
 * This-device Commands screen: queue, running, finished, load gauges.
 */
export function CommandsScreen(props: CommandsScreenProps) {
  const store = props.store ?? createCommandsStore();
  const killTarget = signal<CommandRun | null>(null);
  const killBusy = signal(false);
  /** One load attempt per mount for a session-owned store with no data yet. */
  const externalLoadAttempted = signal(false);

  effect(() => {
    const client = props.client;
    if (client == null) {
      externalLoadAttempted.set(false);
      return;
    }
    if (props.store != null) {
      // Session-owned store: load when this screen opens after a failed connect, and read
      // the list again when it was loaded, so a missed event cannot leave a stale run.
      // Do not detach — event subscriptions belong to the session.
      if (!externalLoadAttempted()) {
        externalLoadAttempted.set(true);
        if (store.runs() == null) {
          void store.loadAll(client);
        } else {
          void store.refresh();
        }
      }
      return;
    }
    void store.loadAll(client);
    cleanup(() => store.detach());
  });

  const groups = () => store.groups();
  const agents = () => props.agents ?? store.agents();
  const tasks = () => store.tasks();
  const killWho = () => {
    const target = killTarget();
    return target == null ? null : describeRun(target, agents(), tasks());
  };
  const memoryWaiting = () =>
    groups().queued.some(
      (run) =>
        run.status.type === "queued" && run.status.reason.type === "memory",
    );

  function openKill(run: CommandRun): void {
    killTarget.set(run);
  }

  async function confirmKill(reason: string | undefined): Promise<void> {
    const target = killTarget();
    if (target == null) {
      return;
    }
    killBusy.set(true);
    try {
      await store.kill(target.id, reason);
      killTarget.set(null);
    } finally {
      killBusy.set(false);
    }
  }

  return (
    <View testID="commands-root" class="flex-1 bg-background">
      <If when={store.loading() && store.runs() == null}>
        <View class="flex-1 items-center justify-center">
          <LoadingIndicator testID="commands-loading" />
        </View>
      </If>
      <If when={store.error() != null && store.runs() == null}>
        <EmptyState
          testID="commands-error"
          title="Could not load commands"
          description={store.error() ?? undefined}
        />
      </If>
      <If when={store.runs() != null}>
        <Scroll class="flex-1" contentClass="px-6 py-5 gap-4">
          <DeviceHeader
            deviceName={props.deviceName}
            deviceMeta={props.deviceMeta}
            load={store.load()}
            limits={store.limits()}
            busy={store.loading()}
            onHeavyChange={(value) => {
              void store.setHeavyCap(value);
            }}
          />
          <If when={memoryWaiting()}>
            <View
              testID="commands-memory-banner"
              class="flex-row items-start gap-2 rounded-(--radius) border border-s-wait/40 bg-s-wait-bg px-3 py-2.5"
            >
              <Text class="text-[13px] leading-[18px] text-foreground flex-1">
                {() => {
                  const ram = store.load()?.ram_used_percent ?? 0;
                  const floor =
                    100 - (store.limits()?.min_ram_available_percent ?? 15);
                  return `Memory at ${ram} %. New heavy commands wait until it drops below ${floor} %.`;
                }}
              </Text>
              <If when={(store.limits()?.heavy_cap ?? 2) > 1}>
                <Button
                  label="Run 1 heavy at a time"
                  size="sm"
                  testID="commands-memory-lower-cap"
                  onPress={() => {
                    void store.setHeavyCap(1);
                  }}
                />
              </If>
            </View>
          </If>
          <If when={store.actionError() != null}>
            <Text
              testID="commands-action-error"
              class="text-[13px] text-destructive"
            >
              {() => store.actionError() ?? ""}
            </Text>
          </If>
          <QueuedSection
            runningLight={store.runningLight()}
            runs={groups().queued}
            projects={props.projects}
            agents={agents()}
            tasks={tasks()}
            onOpenAgent={props.onOpenAgent}
            onOpenTask={props.onOpenTask}
            onRunNext={(id) => {
              void store.runNext(id);
            }}
            onCancel={(id) => {
              void store.cancel(id);
            }}
          />
          <RunningSection
            runs={groups().running}
            projects={props.projects}
            agents={agents()}
            tasks={tasks()}
            onOpenAgent={props.onOpenAgent}
            onOpenTask={props.onOpenTask}
            heavyCap={store.limits()?.heavy_cap}
            runningLight={store.runningLight()}
            onKill={openKill}
          />
          <FinishedSection
            runs={groups().finished}
            projects={props.projects}
            agents={agents()}
            tasks={tasks()}
            onOpenAgent={props.onOpenAgent}
            onOpenTask={props.onOpenTask}
            openId={store.openOutputId()}
            outputLines={store.outputLines()}
            outputLoading={store.outputLoading()}
            onToggleOutput={(id) => {
              void store.toggleOutput(id);
            }}
          />
        </Scroll>
      </If>
      <KillSheet
        open={killTarget() != null}
        argv={killTarget() != null ? tildeHome(formatArgv(killTarget()!.argv)) : ""}
        headline={killWho()?.headline}
        byline={
          killWho() == null
            ? undefined
            : [killWho()!.agentName, killWho()!.taskTitle].filter((part) => part != null).join(" · ")
        }
        busy={killBusy()}
        onClose={() => killTarget.set(null)}
        onConfirm={(reason) => {
          void confirmKill(reason);
        }}
      />
    </View>
  );
}
