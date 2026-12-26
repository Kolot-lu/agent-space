import { Text, View } from "nsh";
import { Badge, Icon, Panel } from "../../ui";
import {
  CommandBody,
  InstallBody,
  InstallingBody,
  ReadyBody,
  SkippedBody,
} from "./git-card-bodies";
import { gitCardPill, gitCardState } from "./git-card-state";
import { GitIdentityForm } from "./git-identity-form";
import type { GitSetupStore } from "./git-store";

export type GitCardProps = {
  readonly store: GitSetupStore;
  /** No project uses git yet: git is optional and can be skipped. */
  readonly optional?: boolean;
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
  readonly testID?: string;
};

/**
 * Git card for provider setup: detects git, installs it per system, and saves the identity
 * every first commit needs.
 */
export function GitCard(props: GitCardProps) {
  const store = props.store;
  const testID = props.testID ?? "git-card";
  const optional = () => props.optional === true;
  const state = () =>
    gitCardState({
      setup: store.setup(),
      loading: store.loading(),
      installing: store.installing(),
      skipped: store.skipped(),
      editing: store.editing(),
    });
  const body = () => ({
    store,
    setup: store.setup()!,
    optional: optional(),
    testID,
  });
  const pill = () => gitCardPill(state());
  const showOptional = () => optional() && state() === "not_installed";
  return (
    <Panel testID={testID} class="p-3.5 gap-3 min-h-[200px]">
      <View class="flex-row items-center gap-2.5">
        <View class="size-8 rounded-lg items-center justify-center bg-muted border border-border">
          <Icon name="code" size={16} color="fg-2" decorative />
        </View>
        <Text class="flex-1 text-[14px] leading-[18px] font-semibold text-foreground">git</Text>
        <Badge status={pill().status} label={pill().label} testID={`${testID}-badge`} />
      </View>
      <Text class="text-[13px] leading-[18px] text-muted-foreground">
        Saves every change, so agents work on branches and you can undo anything.
      </Text>
      <If when={showOptional()}>
        <View
          testID={`${testID}-optional`}
          class="flex-row items-start gap-1.5 px-2.5 py-2 rounded-(--radius) bg-muted"
        >
          <Icon name="lightbulb" size={12} color="fg-2" class="mt-0.5" decorative />
          <Text class="flex-1 text-[12px] leading-[16px] text-fg-2">
            Optional for now: no project uses git yet. You can install it later.
          </Text>
        </View>
      </If>
      <If when={state() === "not_installed" && store.setup()?.install.kind !== "command"}>
        <InstallBody {...body()} />
      </If>
      <If when={state() === "not_installed" && store.setup()?.install.kind === "command"}>
        <CommandBody {...body()} writeClipboard={props.writeClipboard} />
      </If>
      <If when={state() === "installing"}>
        <InstallingBody {...body()} />
      </If>
      <If when={state() === "no_identity"}>
        <View class="flex-1 gap-2">
          <Text class="text-[13px] leading-[18px] text-foreground">
            {`git is installed (${store.setup()?.version ?? ""}). Tell it who you are: this appears on every commit the agents make for you.`}
          </Text>
          <GitIdentityForm store={store} testID={`${testID}-identity`} />
        </View>
      </If>
      <If when={state() === "ready"}>
        <ReadyBody {...body()} />
      </If>
      <If when={state() === "skipped"}>
        <SkippedBody store={store} testID={testID} />
      </If>
    </Panel>
  );
}
