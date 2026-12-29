import { Clipboard, Scroll, Text, View, signal } from "nsh";
import type { BinarySource, SetupFix } from "../../generated";
import { Button, Icon } from "../../ui";
import { ProblemMore, type ProblemRepairActions } from "./card-body-problem-actions";
import { problemPlan } from "./problem-fix";

export type ProblemActions = {
  readonly onSignIn?: () => void;
  readonly onInstall?: () => void;
  readonly onUseBinary?: (path: string) => void;
  readonly repair?: ProblemRepairActions;
};

export type ProblemBodyProps = {
  readonly name: string;
  readonly message: string;
  /** What the daemon says fixes it. */
  readonly fix?: SetupFix;
  readonly fixCommand?: string;
  /** Other copies found on this computer, for the `use_found` fix. */
  readonly found?: readonly string[];
  /** The chosen program, when there is one; the secondary actions need it. */
  readonly binary?: { readonly source: BinarySource };
  readonly busy: boolean;
  readonly actions?: ProblemActions;
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
  readonly testID: string;
};

/** `problem` card body: reason, the fix the daemon chose, other ways out, expandable details. */
export function ProblemBody(props: ProblemBodyProps) {
  const detailsOpen = signal(false);
  const copied = signal(false);
  const plan = () => problemPlan(props.fix, props.name, props.found ?? []);
  function runPrimary(): void {
    const actions = props.actions;
    switch (plan().step) {
      case "sign_in":
        actions?.onSignIn?.();
        return;
      case "reinstall":
        actions?.repair?.onReinstall?.();
        return;
      case "install":
        actions?.onInstall?.();
        return;
      case "use": {
        const path = props.found?.[0];
        if (path != null) {
          actions?.onUseBinary?.(path);
        } else {
          actions?.onInstall?.();
        }
        return;
      }
      default:
    }
  }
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
            {plan().title}
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            {props.message}
          </Text>
        </View>
      </View>
      <If when={plan().step != null}>
        <Button
          label={plan().label}
          variant="primary"
          testID={`${props.testID}-fix`}
          onPress={runPrimary}
          disabled={props.busy}
          busy={props.busy}
        />
      </If>
      <If when={props.binary != null}>
        <ProblemMore
          name={props.name}
          managed={props.binary?.source === "app_managed"}
          primary={plan().step}
          busy={props.busy}
          onInstall={props.actions?.onInstall}
          repair={props.actions?.repair ?? {}}
          testID={props.testID}
        />
      </If>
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
