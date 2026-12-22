import { Text, View, signal } from "nsh";
import { getCommandOutput, type DaemonClient } from "../../api";
import type { CommandId } from "../../generated";
import { Button, LoadingIndicator, LogView, type LogLine } from "../../ui";

export type TasksQueueOutputProps = {
  readonly client: DaemonClient;
  readonly run: CommandId;
  readonly entryId: string;
};

/**
 * Show output for a failed merge check: loads the run log on demand.
 */
export function TasksQueueOutput(props: TasksQueueOutputProps) {
  const open = signal(false);
  const loading = signal(false);
  const lines = signal<LogLine[]>([]);
  const error = signal<string | null>(null);

  return (
    <View class="gap-2">
      <Button
        testID={`tasks-queue-output-${props.entryId}`}
        label={open() ? "Hide output" : "Show output"}
        size="sm"
        icon="terminal"
        variant="ghost"
        accessibilityLabel="Show output of the failed check"
        onPress={() => {
          const next = !open();
          open.set(next);
          if (next && lines().length === 0 && error() == null) {
            void loadOutput(props.client, props.run, loading, lines, error);
          }
        }}
      />
      <If when={open()}>
        <View testID={`tasks-queue-log-wrap-${props.entryId}`}>
          <If when={loading()}>
            <LoadingIndicator
              testID={`tasks-queue-log-loading-${props.entryId}`}
              label="Loading output"
            />
          </If>
          <If when={!loading() && error() != null}>
            <Text
              testID={`tasks-queue-log-error-${props.entryId}`}
              class="text-[13px] text-destructive"
            >
              {error()}
            </Text>
          </If>
          <If when={!loading() && error() == null}>
            <LogView
              testID={`tasks-queue-log-${props.entryId}`}
              lines={lines()}
              followEnd={false}
              class="max-h-[220px]"
            />
          </If>
        </View>
      </If>
    </View>
  );
}

async function loadOutput(
  client: DaemonClient,
  run: CommandId,
  loading: { set: (value: boolean) => void },
  lines: { set: (value: LogLine[]) => void },
  error: { set: (value: string | null) => void },
): Promise<void> {
  loading.set(true);
  try {
    const output = await getCommandOutput(client, run, 200);
    lines.set(
      output.map((text, index) => ({
        id: `${run}-${index}`,
        text,
      })),
    );
    error.set(null);
  } catch (caught) {
    error.set(caught instanceof Error ? caught.message : String(caught));
  } finally {
    loading.set(false);
  }
}
