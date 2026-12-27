import { Scroll, Text, View, effect, signal } from "nsh";
import { errorMessage, removeAgent, type DaemonClient } from "../../api";
import type { Agent, AgentRemoval, CommandRun, UnsavedCheckout } from "../../generated";
import { AlertDialog, Button } from "../../ui";

export type RemoveAgentDialogProps = {
  readonly client: DaemonClient;
  /** The agent to remove. */
  readonly agent: Agent;
  /** Closed: the agent is gone, or the user kept it. */
  readonly onClose: () => void;
};

/**
 * Removes an agent after the user agreed. The first call changes nothing when there is
 * unsaved work or a running command: those are listed and need a second yes.
 */
export function RemoveAgentDialog(props: RemoveAgentDialogProps) {
  /** What the daemon found; set when it did not remove the agent yet. */
  const found = signal<AgentRemoval | null>(null);
  const busy = signal(false);
  const error = signal<string | null>(null);

  // Another agent: nothing that was found or said belongs to it.
  let shownFor = props.agent.id;
  effect(() => {
    const id = props.agent.id;
    if (id !== shownFor) {
      shownFor = id;
      queueMicrotask(() => {
        found.set(null);
        error.set(null);
      });
    }
  });

  async function remove(): Promise<void> {
    if (busy()) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      const result = await removeAgent(props.client, props.agent.id, found() != null);
      if (result.removed) {
        props.onClose();
      } else {
        found.set(result);
      }
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  const unsaved = () => found()?.unsaved ?? [];
  const running = () => found()?.running ?? [];
  const description = (): string => {
    if (found() == null) {
      return "Nothing on disk is deleted: its folder and branch stay, and you can clean them on the Storage page. History stays; unfinished tasks become unassigned and running commands are stopped.";
    }
    return unsaved().length > 0
      ? "This work is not saved to the default branch. It stays on disk, but no agent will carry it on."
      : "These commands are still running and will be stopped.";
  };

  return (
    <AlertDialog
      open
      busy={busy()}
      testID="remove-agent"
      title={`Remove ${props.agent.name}?`}
      description={description()}
      onDismiss={props.onClose}
      actions={
        <>
          <Button label="Cancel" testID="remove-agent-cancel" disabled={busy()} onPress={props.onClose} />
          <Button
            label={found() == null ? "Remove" : "Remove anyway"}
            variant="danger"
            testID="remove-agent-confirm"
            busy={busy()}
            disabled={busy()}
            onPress={() => void remove()}
          />
        </>
      }
    >
      <If when={found() != null}>
        <Scroll class="max-h-[240px]" contentClass="gap-2">
          <Each of={unsaved()} key={(checkout: UnsavedCheckout) => checkout.path}>
            {(checkout) => <UnsavedWork checkout={checkout()} />}
          </Each>
          <Each of={running()} key={(run: CommandRun) => run.id}>
            {(run) => (
              <Text class="text-[12px] leading-[16px] font-mono text-foreground">
                {`Running: ${run().argv.join(" ")}`}
              </Text>
            )}
          </Each>
        </Scroll>
      </If>
      <If when={error() != null}>
        <Text testID="remove-agent-error" class="text-[12px] leading-[16px] text-destructive">
          {error() ?? ""}
        </Text>
      </If>
    </AlertDialog>
  );
}

/** "3 uncommitted files: a, b, c (+1 more)". */
function counted(items: readonly string[], count: number, what: string): string {
  const more = count - items.length;
  const listed = `${items.join(", ")}${more > 0 ? ` (+${more} more)` : ""}`;
  return `${count} ${what}${count === 1 ? "" : "s"}${listed === "" ? "" : `: ${listed}`}`;
}

function UnsavedWork(props: { readonly checkout: UnsavedCheckout }) {
  const place = () =>
    props.checkout.branch == null
      ? props.checkout.path
      : `${props.checkout.path} (${props.checkout.branch})`;
  return (
    <View class="gap-0.5">
      <Text class="text-[12px] leading-[16px] font-mono text-foreground">{place()}</Text>
      <If when={props.checkout.file_count > 0}>
        <Text class="text-[12px] leading-[16px] text-foreground">
          {counted(props.checkout.files, props.checkout.file_count, "uncommitted file")}
        </Text>
      </If>
      <If when={props.checkout.commit_count > 0}>
        <Text class="text-[12px] leading-[16px] text-foreground">
          {counted(props.checkout.commits, props.checkout.commit_count, "unmerged commit")}
        </Text>
      </If>
      <If when={props.checkout.problem != null}>
        <Text class="text-[12px] leading-[16px] text-destructive">{props.checkout.problem ?? ""}</Text>
      </If>
    </View>
  );
}
