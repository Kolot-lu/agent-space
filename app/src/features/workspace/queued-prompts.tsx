import { Text, View } from "nsh";
import type { QueuedPromptDto } from "../../generated";
import { Button, IconButton, TextInput } from "../../ui";
import type { QueuedPromptsState } from "./queued-prompts-state";

export type QueuedPromptsProps = {
  readonly state: QueuedPromptsState;
  /** A turn is running: messages wait for it; otherwise "Send now" flushes them. */
  readonly working: boolean;
  readonly onSendNow: () => void;
  readonly testID?: string;
};

/**
 * Messages waiting for the running turn to end, above the composer: edit, remove, clear, and
 * "Send now" once the agent is idle (after Stop the queue stays until the user sends it).
 */
export function QueuedPrompts(props: QueuedPromptsProps) {
  const testID = () => props.testID ?? "queued-prompts";
  const items = () => props.state.items();
  const title = () =>
    props.working
      ? "Queued · sends when the turn ends"
      : "Queued · waiting for you to send";

  return (
    <If when={items().length > 0}>
      <View
        testID={testID()}
        class="mb-2 rounded-(--radius) border border-border bg-muted/40 flex-none"
        accessibilityLabel={`${items().length} queued messages`}
      >
        <View class="flex-row items-center gap-2 pl-2.5 pr-1.5 h-8 border-b border-border">
          <Text class="text-[11px] leading-[14px] text-fg-2 font-medium">{title()}</Text>
          <Text class="text-[11px] leading-[14px] text-fg-3 font-mono">{`${items().length}`}</Text>
          <View class="flex-1 min-w-0" />
          <If when={!props.working}>
            <Button
              testID={`${testID()}-send-now`}
              label="Send now"
              variant="primary"
              size="sm"
              onPress={props.onSendNow}
            />
          </If>
          <Button
            testID={`${testID()}-clear`}
            label="Clear"
            variant="ghost"
            size="sm"
            onPress={() => void props.state.clear()}
          />
        </View>
        <Each of={[...items()]} key={(item: QueuedPromptDto) => item.id}>
          {(item, index) => (
            <QueuedRow
              item={item()}
              position={index() + 1}
              state={props.state}
              testID={`${testID()}-item-${index() + 1}`}
            />
          )}
        </Each>
        <If when={props.state.error() != null}>
          <Text
            testID={`${testID()}-error`}
            class="px-2.5 pb-1.5 text-[11px] leading-[14px] text-destructive"
          >
            {props.state.error() ?? ""}
          </Text>
        </If>
      </View>
    </If>
  );
}

function QueuedRow(props: {
  readonly item: QueuedPromptDto;
  readonly position: number;
  readonly state: QueuedPromptsState;
  readonly testID: string;
}) {
  const editing = () => props.state.editingId() === props.item.id;
  const files = () => props.item.attachments.length;
  const summary = () => {
    const text = props.item.text.trim();
    const attached = files() > 0 ? ` · ${files()} file${files() === 1 ? "" : "s"}` : "";
    return `${text === "" ? "(attachments only)" : text}${attached}`;
  };

  return (
    <View testID={props.testID} class="flex-row items-start gap-2 pl-2.5 pr-1.5 py-1.5">
      <Text class="w-4 text-[11px] leading-[20px] text-fg-3 font-mono">{`${props.position}`}</Text>
      <If when={!editing()}>
        <Text
          testID={`${props.testID}-text`}
          class="flex-1 min-w-0 text-[13px] leading-[20px] text-foreground"
          style={{ numberOfLines: 2 }}
        >
          {summary()}
        </Text>
        <IconButton
          testID={`${props.testID}-edit`}
          icon="pencil"
          accessibilityLabel="Edit queued message"
          variant="ghost"
          size="sm"
          onPress={() => props.state.startEdit(props.item)}
        />
        <IconButton
          testID={`${props.testID}-remove`}
          icon="x"
          accessibilityLabel="Remove queued message"
          variant="ghost"
          size="sm"
          onPress={() => void props.state.remove(props.item.id)}
        />
      </If>
      <If when={editing()}>
        <View class="flex-1 min-w-0 gap-1.5">
          <TextInput
            testID={`${props.testID}-input`}
            value={props.state.editText()}
            onChange={(value) => props.state.editText.set(value)}
            multiline
            accessibilityLabel="Queued message text"
          />
          <View class="flex-row items-center gap-1.5 justify-end">
            <Button
              testID={`${props.testID}-cancel`}
              label="Cancel"
              variant="ghost"
              size="sm"
              onPress={() => props.state.cancelEdit()}
            />
            <Button
              testID={`${props.testID}-save`}
              label="Save"
              variant="primary"
              size="sm"
              onPress={() => void props.state.saveEdit()}
            />
          </View>
        </View>
      </If>
    </View>
  );
}
