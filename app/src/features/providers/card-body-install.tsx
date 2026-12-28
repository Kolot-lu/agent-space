import { Text, View } from "nsh";
import type { InstallStep, ProviderSetupStatus } from "../../generated";
import { Button, Icon, ProgressBar } from "../../ui";
import { installPercent, installStepLabel } from "./card-state";

const STEPS: readonly InstallStep[] = ["download", "verify", "unpack"];

/**
 * Download size/source footnote shared by not_installed and installing.
 */
export function installSourceHint(
  sizeHint: string | undefined,
  sourceHint: string | undefined,
  kind: "download" | "progress",
): string {
  if (sizeHint != null && sourceHint != null) {
    return kind === "download"
      ? `We download it for you · ${sizeHint} from ${sourceHint}`
      : `${sizeHint} from ${sourceHint}`;
  }
  return kind === "download" ? "We download it for you" : "";
}

export type NotInstalledBodyProps = {
  readonly plan: string;
  readonly sizeHint?: string;
  readonly sourceHint?: string;
  readonly busy: boolean;
  readonly onInstall?: () => void;
  readonly testID: string;
};

/** `not_installed` card body: Install + size/source note. */
export function NotInstalledBody(props: NotInstalledBodyProps) {
  const hint = installSourceHint(props.sizeHint, props.sourceHint, "download");
  return (
    <View class="flex-1 gap-3 justify-between">
      <Text class="text-[13px] leading-[18px] text-foreground">{props.plan}</Text>
      <View class="gap-1.5">
        <Button
          label="Install"
          variant="primary"
          testID={`${props.testID}-install`}
          onPress={props.onInstall}
          disabled={props.busy}
          busy={props.busy}
          class="self-stretch"
        />
        <Text class="text-[12px] leading-[16px] text-fg-3 text-center">{hint}</Text>
      </View>
    </View>
  );
}

export type InstallingBodyProps = {
  readonly progress: ProviderSetupStatus["install"];
  readonly sizeHint?: string;
  readonly sourceHint?: string;
  readonly busy: boolean;
  readonly onCancel?: () => void;
  readonly testID: string;
};

/** `installing` card body: steps, progress bar, Cancel. */
export function InstallingBody(props: InstallingBodyProps) {
  const current = props.progress?.step ?? "download";
  const currentIndex = STEPS.indexOf(current);
  const pct = installPercent(props.progress);
  const hint = installSourceHint(props.sizeHint, props.sourceHint, "progress");
  return (
    <View class="flex-1 gap-3 justify-between">
      <View class="gap-1.5">
        <Each of={[...STEPS]}>
          {(step) => {
            const index = STEPS.indexOf(step());
            const done = index < currentIndex;
            const active = index === currentIndex;
            const note = active && current === "download" ? `${pct} %` : "";
            return (
              <View class="flex-row items-center gap-2">
                <Icon
                  name={done ? "check-circle" : active ? "activity" : "circle"}
                  size={12}
                  color={done ? "s-done" : active ? "foreground" : "fg-3"}
                  decorative
                />
                <Text
                  class={[
                    "flex-1 text-[13px] leading-[18px]",
                    active ? "font-semibold text-foreground" : "text-fg-3",
                    done ? "text-s-done" : "",
                  ].join(" ")}
                >
                  {installStepLabel(step())}
                </Text>
                <If when={note !== ""}>
                  <Text class="text-[12px] text-fg-3 tabular-nums">{note}</Text>
                </If>
              </View>
            );
          }}
        </Each>
        <ProgressBar
          value={pct}
          thick
          testID={`${props.testID}-progress`}
          accessibilityLabel="Install progress"
        />
      </View>
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[12px] text-fg-3">{hint}</Text>
        <Button
          label="Cancel"
          size="sm"
          testID={`${props.testID}-cancel-install`}
          onPress={props.onCancel}
          disabled={props.busy}
        />
      </View>
    </View>
  );
}

export type NeedsAdapterBodyProps = {
  readonly message: string;
  /** Download size, when known. */
  readonly size?: string;
  readonly busy: boolean;
  readonly onInstall?: () => void;
  readonly testID: string;
};

/** The CLI is here; KAS still has to download the adapter it starts it with. */
export function NeedsAdapterBody(props: NeedsAdapterBodyProps) {
  return (
    <View class="flex-1 gap-3 justify-between">
      <Text class="text-[13px] leading-[18px] text-foreground">{props.message}</Text>
      <Button
        label={
          props.size == null ? "Download adapter" : `Download adapter (${props.size})`
        }
        variant="primary"
        testID={`${props.testID}-adapter`}
        onPress={props.onInstall}
        disabled={props.busy}
        busy={props.busy}
        class="self-stretch"
      />
    </View>
  );
}
