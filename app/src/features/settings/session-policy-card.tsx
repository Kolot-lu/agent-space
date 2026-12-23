import { Text, View, cleanup, effect, signal } from "nsh";
import {
  errorMessage,
  getSessionPolicy,
  setSessionPolicy,
  type DaemonClient,
  type SessionPolicyView,
} from "../../api";
import type { SessionPolicy } from "../../generated";
import { waitUntilOpen } from "../storage/wait-open";
import { Icon, Panel, SegmentedControl, Stepper, Switch } from "../../ui";
import { ResourceRow } from "./resources-limits-card";

const IDLE_CHOICES: readonly number[] = [0, 5, 15, 30, 60, 120];
const MAX_LIVE_CAP = 64;

/** Segmented label for an idle timeout in minutes (0 = never). */
export function idleChoiceLabel(minutes: number): string {
  if (minutes === 0) {
    return "Never";
  }
  return minutes >= 60 && minutes % 60 === 0 ? `${minutes / 60} h` : `${minutes} min`;
}

/** Idle-timeout options, keeping a stored value that is not one of the presets. */
export function idleOptions(current: number): { value: string; label: string }[] {
  const values = IDLE_CHOICES.includes(current)
    ? IDLE_CHOICES
    : [...IDLE_CHOICES, current].sort((a, b) => a - b);
  return values.map((minutes) => ({ value: String(minutes), label: idleChoiceLabel(minutes) }));
}

export type SessionPolicyCardProps = {
  readonly client: DaemonClient;
};

/**
 * Settings › Resources card "Agent sessions": idle timeouts per role, sleep on task
 * approval and the live-session cap. Every change is saved at once.
 */
export function SessionPolicyCard(props: SessionPolicyCardProps) {
  const view = signal<SessionPolicyView | null>(null);
  const saving = signal(false);
  const error = signal<string | null>(null);

  effect(() => {
    const client = props.client;
    let alive = true;
    void waitUntilOpen(client, () => alive)
      .then(() => getSessionPolicy(client))
      .then((loaded) => alive && view.set(loaded))
      .catch((err: unknown) => alive && error.set(errorMessage(err)));
    cleanup(() => {
      alive = false;
    });
  });

  async function save(patch: Partial<SessionPolicy>): Promise<void> {
    const current = view();
    if (current == null) {
      return;
    }
    saving.set(true);
    error.set(null);
    try {
      view.set(await setSessionPolicy(props.client, { ...current.policy, ...patch }));
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      saving.set(false);
    }
  }

  return (
    <Panel testID="session-policy-card" class="px-4 py-1">
      <View class="flex-row items-center gap-2.5 py-2.5 border-b border-border flex-wrap">
        <Icon name="layers" size={12} color="fg-2" decorative />
        <Text class="flex-1 text-[13px] font-semibold text-foreground">Agent sessions</Text>
        <Text class="text-[12px] text-fg-3">
          Closed agents keep their history and workspace and wake on the next message.
        </Text>
      </View>
      <If
        when={view()}
        else={
          <Text testID="session-policy-loading" class="py-3 text-[13px] text-muted-foreground">
            {error() ?? "Loading sessions…"}
          </Text>
        }
      >
        {(loaded) => (
          <SessionPolicyRows
            view={loaded()}
            saving={saving()}
            onSave={(patch) => void save(patch)}
          />
        )}
      </If>
      <If when={view() != null && error() != null}>
        <Text testID="session-policy-error" class="pb-3 text-[12px] text-destructive">
          {error()}
        </Text>
      </If>
    </Panel>
  );
}

function SessionPolicyRows(props: {
  readonly view: SessionPolicyView;
  readonly saving: boolean;
  readonly onSave: (patch: Partial<SessionPolicy>) => void;
}) {
  const policy = () => props.view.policy;
  const manualCap = (): number | null => {
    const cap = policy().live_cap;
    return cap.type === "manual" ? cap.cap : null;
  };
  return (
    <>
      <ResourceRow
        title="Close idle workers after"
        help="A sleeping worker frees its memory until you message it."
        testID="session-policy-worker"
        wrap
      >
        <SegmentedControl
          options={idleOptions(policy().worker_idle_minutes)}
          value={String(policy().worker_idle_minutes)}
          disabled={props.saving}
          testID="session-policy-worker-seg"
          accessibilityLabel="Close idle workers after"
          onChange={(value) => props.onSave({ worker_idle_minutes: Number(value) })}
        />
      </ResourceRow>
      <ResourceRow
        title="Close idle coordinators after"
        help="Coordinators also sleep after a longer pause."
        testID="session-policy-coordinator"
        wrap
      >
        <SegmentedControl
          options={idleOptions(policy().coordinator_idle_minutes)}
          value={String(policy().coordinator_idle_minutes)}
          disabled={props.saving}
          testID="session-policy-coordinator-seg"
          accessibilityLabel="Close idle coordinators after"
          onChange={(value) => props.onSave({ coordinator_idle_minutes: Number(value) })}
        />
      </ResourceRow>
      <ResourceRow
        title="Close a worker's session when its task is approved"
        help="Skipped while the worker has other active tasks."
        testID="session-policy-task-done"
      >
        <Switch
          checked={policy().sleep_on_task_done}
          disabled={props.saving}
          testID="session-policy-task-done-switch"
          accessibilityLabel="Close a worker's session when its task is approved"
          onChange={(checked) => props.onSave({ sleep_on_task_done: checked })}
        />
      </ResourceRow>
      <ResourceRow
        title="Live agent sessions"
        help={
          manualCap() == null
            ? `Automatic: ${props.view.autoCap} on this device, from free memory.`
            : "More agents wait in a queue and start when a session closes."
        }
        testID="session-policy-cap"
        wrap
        last
      >
        <View class="flex-row items-center gap-2">
          <SegmentedControl
            options={[
              { value: "auto", label: "Auto" },
              { value: "manual", label: "Manual" },
            ]}
            value={policy().live_cap.type}
            disabled={props.saving}
            testID="session-policy-cap-seg"
            accessibilityLabel="Live agent sessions"
            onChange={(mode) =>
              props.onSave({
                live_cap:
                  mode === "auto" ? { type: "auto" } : { type: "manual", cap: props.view.autoCap },
              })
            }
          />
          <If when={manualCap()}>
            {(cap) => (
              <Stepper
                value={cap()}
                min={1}
                max={MAX_LIVE_CAP}
                disabled={props.saving}
                testID="session-policy-cap-stepper"
                accessibilityLabel="Live agent sessions"
                onChange={(next) => props.onSave({ live_cap: { type: "manual", cap: next } })}
              />
            )}
          </If>
        </View>
      </ResourceRow>
    </>
  );
}
