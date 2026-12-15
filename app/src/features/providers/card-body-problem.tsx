import { Clipboard, Scroll, Text, View, signal } from "nsh";
import { Button, Icon } from "../../ui";

function problemTitle(message: string, name: string): string {
  const lower = message.toLowerCase();
  if (lower.includes("session") || lower.includes("sign-in") || lower.includes("login")) {
    return "Sign-in expired";
  }
  if (lower.includes("internet") || lower.includes("download") || lower.includes("install")) {
    return "Install failed";
  }
  return `${name} needs attention`;
}

export type ProblemBodyProps = {
  readonly name: string;
  readonly message: string;
  readonly fixCommand?: string;
  readonly busy: boolean;
  readonly onFix?: () => void;
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
  readonly testID: string;
};

/** `problem` card body: reason, fix, expandable details. */
export function ProblemBody(props: ProblemBodyProps) {
  const detailsOpen = signal(false);
  const copied = signal(false);
  const write = props.writeClipboard ?? ((text: string) => Clipboard.writeText(text));
  async function copyCommand(): Promise<void> {
    const cmd = props.fixCommand;
    if (cmd == null || cmd === "") {
      return;
    }
    const result = await write(cmd);
    if (result === "written" || result === "requested") {
      copied.set(true);
    }
  }
  return (
    <View class="flex-1 gap-2.5">
      <View class="flex-row items-start gap-1.5">
        <Icon name="warn" size={16} color="s-fail" class="mt-0.5" decorative />
        <View class="flex-1 gap-0.5 min-w-0">
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            {problemTitle(props.message, props.name)}
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            {props.message}
          </Text>
        </View>
      </View>
      <Button
        label="Sign in again"
        variant="primary"
        testID={`${props.testID}-fix`}
        onPress={props.onFix}
        disabled={props.busy}
        busy={props.busy}
      />
      <Button
        label="Show details"
        variant="ghost"
        size="sm"
        icon={detailsOpen() ? "chev-down" : "chev-right"}
        testID={`${props.testID}-details-toggle`}
        onPress={() => detailsOpen.set(!detailsOpen())}
        class="self-start"
      />
      <If when={detailsOpen()}>
        <View class="gap-2">
          <Scroll
            testID={`${props.testID}-details`}
            class="max-h-[120px] bg-term-bg rounded-(--radius) border border-border"
            contentClass="p-2.5"
          >
            <Text class="font-mono text-[11px] leading-[16px] text-term-fg">
              {props.message}
            </Text>
          </Scroll>
          <If when={props.fixCommand != null && props.fixCommand !== ""}>
            <View class="flex-row items-center gap-1.5">
              <Text
                testID={`${props.testID}-fix-command`}
                class="flex-1 min-w-0 text-[11px] font-mono text-fg-3 truncate"
              >
                {props.fixCommand}
              </Text>
              <Button
                label={copied() ? "Copied" : "Copy"}
                size="sm"
                testID={`${props.testID}-copy`}
                onPress={() => void copyCommand()}
              />
            </View>
          </If>
        </View>
      </If>
    </View>
  );
}
