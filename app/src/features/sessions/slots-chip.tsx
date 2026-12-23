import { Text, View, signal } from "nsh";
import { Popover } from "nsh/base";
import { errorMessage } from "../../api";
import type { Agent, AgentId, SessionSlots } from "../../generated";
import { Button, ComposerChip } from "../../ui";
import type { SessionsStore } from "./store";

export type SessionSlotsChipProps = {
  readonly store: SessionsStore;
  /** Agents of the open project, to name queued agents. */
  readonly agents: readonly Agent[];
  readonly testID?: string;
};

/** Chip text: live / cap, plus the queue when one waits. */
export function slotsChipLabel(slots: SessionSlots): string {
  const base = `Sessions ${slots.live}/${slots.cap}`;
  return slots.queued.length > 0 ? `${base} · ${slots.queued.length} queued` : base;
}

/** Shown only when agents wait for a slot or every slot is taken. */
export function slotsChipVisible(slots: SessionSlots | null): boolean {
  return slots != null && (slots.queued.length > 0 || slots.live >= slots.cap);
}

/**
 * Agents sidebar chip "Sessions 5/6 · 2 queued"; opens the queue with Start now per agent
 * and the asleep count.
 */
export function SessionSlotsChip(props: SessionSlotsChipProps) {
  const open = signal(false);
  const starting = signal<AgentId | null>(null);
  const error = signal<string | null>(null);
  const testID = props.testID ?? "sessions-chip";
  const nameOf = (id: AgentId): string =>
    props.agents.find((agent) => agent.id === id)?.name ?? "Agent in another project";

  async function startNow(id: AgentId): Promise<void> {
    starting.set(id);
    error.set(null);
    try {
      await props.store.run("start_queued_now", id);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      starting.set(null);
    }
  }

  return (
    <If when={slotsChipVisible(props.store.slots()) ? props.store.slots() : null}>
      {(slots) => (
        <Popover
          open={open()}
          onOpenChange={(event) => open.set(event.open)}
          placement="bottom"
          align="start"
          offset={4}
          margin={8}
          popupClass="w-[264px] rounded-(--radius) border border-border bg-popover p-3 gap-2 shadow-sm"
          trigger={
            <ComposerChip
              interactive
              testID={testID}
              icon="layers"
              label={slotsChipLabel(slots())}
              accessibilityLabel={slotsChipLabel(slots())}
              expanded={open()}
            />
          }
        >
          <If when={open()}>
            <View testID={`${testID}-popover`} class="gap-2">
              <Text class="text-[13px] leading-[18px] font-semibold text-popover-foreground">
                Agent sessions
              </Text>
              <Text class="text-[12px] leading-[16px] text-muted-foreground">
                {`${slots().live} of ${slots().cap} live · ${slots().asleep} asleep`}
              </Text>
              <If when={slots().queued.length === 0}>
                <Text class="text-[12px] leading-[16px] text-fg-3">
                  Nothing waits for a slot.
                </Text>
              </If>
              <Each of={slots().queued} key={(start) => start.agent}>
                {(start, index) => (
                  <View
                    testID={`${testID}-queued-${start().agent}`}
                    class="flex-row items-center gap-2 min-w-0"
                  >
                    <Text class="w-5 text-[12px] leading-[16px] text-fg-3 tabular-nums">
                      {`#${index() + 1}`}
                    </Text>
                    <Text class="flex-1 min-w-0 font-mono text-[12px] leading-[16px] text-popover-foreground truncate">
                      {nameOf(start().agent)}
                    </Text>
                    <Button
                      label="Start now"
                      size="sm"
                      testID={`${testID}-start-${start().agent}`}
                      busy={starting() === start().agent}
                      disabled={starting() != null}
                      onPress={() => void startNow(start().agent)}
                    />
                  </View>
                )}
              </Each>
              <Text class="text-[11px] leading-[14px] text-fg-3">
                Closed agents keep their history and wake on the next message.
              </Text>
              <If when={error() != null}>
                <Text class="text-[12px] leading-[16px] text-destructive">{error()}</Text>
              </If>
            </View>
          </If>
        </Popover>
      )}
    </If>
  );
}
