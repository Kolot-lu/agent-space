import { Scroll, Text, View, signal } from "nsh";
import type { Agent, AgentId, Message } from "../../generated";
import { EmptyState, LoadingIndicator, Panel, SegmentedControl } from "../../ui";
import { MessageRow, type MessageRowActions } from "./message-row";
import { filterMessagesByAgent } from "./upsert-message";

export type MessagesScreenProps = {
  readonly messages: readonly Message[] | null;
  readonly agents: readonly Agent[];
  readonly loading?: boolean;
  /** Approve/Reject/Open on messages that carry a target. */
  readonly actions?: MessageRowActions;
};

const ALL_FILTER = "all";

/**
 * Messages timeline: newest first, filterable by agent.
 */
export function MessagesScreen(props: MessagesScreenProps) {
  const filter = signal<string>(ALL_FILTER);

  const options = () => [
    { value: ALL_FILTER, label: "All agents" },
    // The list may name removed agents too; they are not offered.
    ...props.agents
      .filter((a) => a.removed_at == null)
      .map((a) => ({ value: a.id, label: a.name })),
  ];

  const visible = () => {
    const list = props.messages;
    if (list == null) {
      return [];
    }
    const selected = filter();
    const agentId: AgentId | null =
      selected === ALL_FILTER ? null : (selected as AgentId);
    return filterMessagesByAgent(list, agentId);
  };

  function isEmptyList(): boolean {
    return (
      props.messages != null &&
      props.messages.length === 0 &&
      props.loading !== true
    );
  }

  function isFilteredEmpty(): boolean {
    return (
      props.messages != null &&
      props.messages.length > 0 &&
      visible().length === 0
    );
  }

  return (
    <View
      testID="messages-screen"
      class="flex-1 min-w-0 flex-col bg-background"
    >
      <View class="px-5 pt-[18px] pb-3 gap-2 flex-none">
        <View class="gap-0.5">
          <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
            Messages
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            What agents tell each other. The coordinator reads everything.
          </Text>
        </View>
        <SegmentedControl
          testID="messages-agent-filter"
          accessibilityLabel="Filter by agent"
          options={options()}
          value={filter()}
          onChange={(value) => filter.set(value)}
        />
      </View>

      <If when={props.messages == null && props.loading === true}>
        <View testID="messages-loading" class="px-5 py-8">
          <LoadingIndicator label="Loading messages" />
        </View>
      </If>

      <If when={isEmptyList()}>
        <EmptyState testID="messages-empty" title="No messages yet." />
      </If>

      <If when={props.messages != null && props.messages.length > 0}>
        <Scroll class="flex-1 min-h-0" contentClass="px-5 pb-5">
          <Panel testID="messages-list" class="overflow-hidden">
            <Each of={visible()} key={(m: Message) => m.id}>
              {(message) => (
                <MessageRow
                  testID={`message-row-${message().id}`}
                  message={message()}
                  agents={props.agents}
                  actions={props.actions}
                />
              )}
            </Each>
            <If when={isFilteredEmpty()}>
              <Text
                testID="messages-filter-empty"
                class="text-[13px] text-muted-foreground px-3 py-4"
              >
                No messages match these filters.
              </Text>
            </If>
          </Panel>
        </Scroll>
      </If>
    </View>
  );
}
