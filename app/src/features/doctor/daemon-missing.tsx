import { Clipboard, Text, View, signal } from "nsh";
import process from "process";
import { isWindows } from "../../api/daemon-binary";
import { AppIconTile, Button, PRODUCT_NAME, Panel } from "../../ui";

export type DaemonMissingProps = {
  /** One-line command that installs the daemon on this system. */
  readonly command: string;
  /** Starts the daemon again after the install. */
  readonly onRetry?: () => void;
  /** `process.platform` value; defaults to the running system. Windows must restart the app to see the new PATH. */
  readonly platform?: string;
  /** Injected for tests; defaults to Clipboard.writeText. */
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
};

/**
 * First-run card for a machine where the daemon program (`kas`) cannot be started:
 * says what is missing and gives the install command with a copy button.
 */
export function DaemonMissing(props: DaemonMissingProps) {
  const copied = signal(false);
  const windows = isWindows(props.platform ?? process.platform);
  const write = props.writeClipboard ?? ((text: string) => Clipboard.writeText(text));

  async function copy(): Promise<void> {
    const result = await write(props.command);
    copied.set(result === "written" || result === "requested");
  }

  return (
    <View testID="daemon-missing" class="flex-1 bg-background items-center px-6 py-10">
      <View class="w-full max-w-[640px] gap-5">
        <View class="flex-row items-center gap-3.5">
          <AppIconTile testID="daemon-missing-icon" />
          <View class="flex-1 gap-1 min-w-0">
            <Text
              testID="daemon-missing-title"
              class="text-[20px] leading-[26px] font-semibold text-foreground"
            >
              {`${PRODUCT_NAME} needs its daemon`}
            </Text>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">
              The daemon program (kas) runs your agents. It was not found on this machine.
            </Text>
          </View>
        </View>
        <Panel class="gap-3 p-4">
          <Text class="text-[13px] leading-[18px] text-foreground">
            {windows
              ? "Run this command in PowerShell, then restart the app."
              : "Run this command in a terminal, then press Retry."}
          </Text>
          <View class="rounded-md border border-border bg-muted px-3 py-2.5">
            <Text
              testID="daemon-missing-command"
              class="text-[12px] leading-[18px] font-mono text-foreground"
            >
              {props.command}
            </Text>
          </View>
          <View class="flex-row items-center gap-2.5">
            <Button
              label={copied() ? "Copied" : "Copy command"}
              testID="daemon-missing-copy"
              onPress={() => void copy()}
            />
            <If when={!windows}>
              <Button
                label="Retry"
                variant="primary"
                testID="daemon-missing-retry"
                onPress={props.onRetry}
              />
            </If>
          </View>
        </Panel>
      </View>
    </View>
  );
}
