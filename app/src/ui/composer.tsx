import { Text, View, signal } from "nsh";
import { Input } from "nsh/base";
import { Button } from "./button";

const MIN_INPUT_HEIGHT = 40;
const DEFAULT_MAX_INPUT_HEIGHT = 280;
const VERTICAL_PADDING = 16;

export type ComposerProps = {
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly onSend: () => void;
  readonly placeholder?: string;
  readonly accessibilityLabel?: string;
  readonly disabled?: boolean;
  readonly sending?: boolean;
  readonly testID?: string;
  readonly sendTestID?: string;
  /** Cap for the growing field (~40% of a typical pane). */
  readonly maxHeight?: number;
};

/**
 * Shared Feed / agent chat input: Enter sends, Shift+Enter new line, grows then scrolls.
 *
 * Enter / Shift+Enter come from multiline + `submitBehavior="submit"` (IME commit does not send).
 * Key policy for unit tests: {@link composerKeyAction} in `composer-keys.ts`.
 */
export function Composer(props: ComposerProps) {
  const height = signal(MIN_INPUT_HEIGHT);
  const testID = () => props.testID ?? "composer";
  const sendTestID = () => props.sendTestID ?? `${testID()}-send`;
  const maxHeight = () => props.maxHeight ?? DEFAULT_MAX_INPUT_HEIGHT;
  const canSend = () => props.value.trim() !== "" && props.disabled !== true;

  function grow(contentHeight: number): void {
    const next = Math.min(
      maxHeight(),
      Math.max(MIN_INPUT_HEIGHT, contentHeight + VERTICAL_PADDING),
    );
    height.set(next);
  }

  function trySend(): void {
    if (!canSend()) {
      return;
    }
    props.onSend();
  }

  return (
    <View class="gap-1.5 flex-none">
      <View class="flex-row items-end gap-2">
        <Input
          testID={testID()}
          value={props.value}
          onChange={({ value }) => props.onChange(value)}
          onSubmit={() => trySend()}
          onContentSizeChange={({ size }) => grow(size.height)}
          placeholder={props.placeholder}
          accessibilityLabel={props.accessibilityLabel}
          multiline
          submitBehavior="submit"
          returnKeyType="send"
          disabled={props.disabled === true || props.sending === true}
          style={{
            height: height(),
            maxHeight: maxHeight(),
            flexGrow: 1,
            flexShrink: 1,
            minWidth: 0,
            paddingHorizontal: 10,
            paddingVertical: 8,
          }}
          class={[
            "rounded-(--radius) border border-input bg-card",
            "text-foreground text-[13px] placeholder:text-fg-3",
            "focus-visible:outline-2 focus-visible:outline-ring",
            "disabled:opacity-50",
          ].join(" ")}
        />
        <Button
          label="Send"
          variant="primary"
          testID={sendTestID()}
          disabled={!canSend() || props.sending === true}
          busy={props.sending === true}
          onPress={trySend}
        />
      </View>
      <Text
        testID={`${testID()}-hint`}
        class="px-0.5 text-[11px] leading-[14px] text-fg-3"
      >
        Enter to send · Shift+Enter for a new line
      </Text>
    </View>
  );
}
