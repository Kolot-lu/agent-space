import { Clipboard, Text, View, signal } from "nsh";
import type { GitSetupDto } from "../../generated";
import { Button, Icon } from "../../ui";
import { FieldError } from "../settings/field-error";
import type { GitSetupStore } from "./git-store";

type Write = (text: string) => Promise<"written" | "failed" | "requested">;

const HOW: Record<"installer" | "winget", string> = {
  installer: "Opens Apple’s installer (Command Line Tools) · about 5 min",
  winget: "Installs quietly in the background · 58 MB from git-scm.com",
};

export type BodyProps = {
  readonly store: GitSetupStore;
  readonly setup: GitSetupDto;
  readonly optional: boolean;
  readonly testID: string;
};

/** Not installed on macOS or Windows: one Install button. */
export function InstallBody(props: BodyProps) {
  const kind = () => (props.setup.install.kind === "winget" ? "winget" : "installer");
  return (
    <View class="flex-1 gap-1.5 justify-end">
      <Button
        label="Install git"
        variant="primary"
        icon="download"
        testID={`${props.testID}-install`}
        onPress={() => void props.store.install()}
        class="self-stretch"
      />
      <Text class="text-[12px] leading-[16px] text-fg-3 text-center">{HOW[kind()]}</Text>
      <FieldError testID={`${props.testID}-error`} message={props.store.error()} />
      <If when={props.optional}>
        <Button
          label="Skip for now"
          variant="ghost"
          size="sm"
          testID={`${props.testID}-skip`}
          onPress={props.store.skip}
          class="self-center"
        />
      </If>
    </View>
  );
}

/** Not installed on Linux: the command for this distro, Copy, Check again. */
export function CommandBody(props: BodyProps & { readonly writeClipboard?: Write }) {
  const copied = signal(false);
  const write: Write = props.writeClipboard ?? ((text) => Clipboard.writeText(text));
  const command = () =>
    props.setup.install.kind === "command" ? props.setup.install.text : "";
  async function copy(): Promise<void> {
    const result = await write(command());
    if (result === "written" || result === "requested") {
      copied.set(true);
    }
  }
  return (
    <View class="flex-1 gap-2.5">
      <Text class="text-[13px] leading-[18px] text-foreground">
        Run this one command in a terminal, then come back.
      </Text>
      <View class="flex-row items-center gap-1.5 pl-2.5 pr-1 py-1 rounded-(--radius) border border-border bg-term-bg">
        <Text
          testID={`${props.testID}-command`}
          class="flex-1 min-w-0 font-mono text-[12px] text-term-fg"
        >
          {command()}
        </Text>
        <Button
          label={copied() ? "Copied" : "Copy"}
          size="sm"
          testID={`${props.testID}-copy`}
          onPress={() => void copy()}
        />
      </View>
      <View class="flex-row gap-2 mt-auto">
        <Button
          label="Check again"
          icon="refresh"
          testID={`${props.testID}-check`}
          onPress={() => void props.store.refresh()}
          class="flex-1"
        />
        <If when={props.optional}>
          <Button
            label="Skip"
            variant="ghost"
            testID={`${props.testID}-skip`}
            onPress={props.store.skip}
          />
        </If>
      </View>
    </View>
  );
}

/** Waiting for Apple's installer (macOS) or winget (Windows). */
export function InstallingBody(props: BodyProps) {
  const mac = () => props.setup.install.kind !== "winget";
  return (
    <View class="flex-1 gap-2.5">
      <If when={mac()}>
        <View class="gap-0.5">
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            Finish in Apple’s installer
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            Click Install in the window that opened. This card updates by itself.
          </Text>
        </View>
      </If>
      <If when={!mac()}>
        <View class="gap-0.5">
          <View class="flex-row items-center gap-2">
            <Icon name="refresh" size={12} color="fg-3" decorative />
            <Text class="flex-1 text-[13px] leading-[18px] text-foreground">
              Installing Git for Windows in the background…
            </Text>
          </View>
          <Text class="text-[12px] leading-[16px] text-fg-3">
            No windows to click through. 58 MB from git-scm.com.
          </Text>
        </View>
      </If>
      <If when={mac()}>
        <View class="flex-row justify-end mt-auto">
          <Button
            label="Cancel"
            size="sm"
            testID={`${props.testID}-cancel`}
            onPress={props.store.cancelInstall}
          />
        </View>
      </If>
    </View>
  );
}

/** Installed with an identity: who commits, and a way to change it. */
export function ReadyBody(props: BodyProps) {
  const version = () => props.setup.version ?? "";
  return (
    <View class="flex-1 gap-2.5">
      <View class="flex-row items-center gap-1.5 flex-wrap">
        <Icon name="check-circle" size={16} color="s-done" decorative />
        <Text testID={`${props.testID}-name`} class="text-[13px] font-semibold text-foreground">
          {props.setup.name ?? ""}
        </Text>
        <Text testID={`${props.testID}-email`} class="text-[13px] text-muted-foreground">
          {props.setup.email ?? ""}
        </Text>
      </View>
      <Text testID={`${props.testID}-version`} class="text-[12px] leading-[16px] text-fg-3">
        {`git ${version()} · commits are signed with this name`}
      </Text>
      <View class="mt-auto">
        <Button
          label="Change name or email"
          testID={`${props.testID}-edit`}
          onPress={props.store.edit}
          class="self-stretch"
        />
      </View>
    </View>
  );
}

/** The user chose to go on without git. */
export function SkippedBody(props: { readonly store: GitSetupStore; readonly testID: string }) {
  return (
    <View class="flex-1 gap-2.5">
      <Text class="text-[13px] leading-[18px] text-muted-foreground">
        Skipped. Projects without git still work: agents edit files in place, without branches or
        undo.
      </Text>
      <View class="mt-auto">
        <Button
          label="Install git"
          testID={`${props.testID}-unskip`}
          onPress={props.store.unskip}
          class="self-stretch"
        />
      </View>
    </View>
  );
}
