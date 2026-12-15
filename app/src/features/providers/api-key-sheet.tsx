import { Text, View, signal } from "nsh";
import { Dialog } from "nsh/base";
import { Button, TextInput } from "../../ui";
import { FieldError } from "../settings/field-error";
import { providerMeta } from "./provider-meta";

export type ApiKeySheetProps = {
  readonly open: boolean;
  readonly provider: string | null;
  readonly error?: string | null;
  readonly busy?: boolean;
  readonly onClose: () => void;
  readonly onSave: (key: string) => void;
};

/**
 * API key dialog (design `Main` apikey view). No Test key — protocol has no probe command.
 */
export function ApiKeySheet(props: ApiKeySheetProps) {
  const key = signal("");
  const shown = signal(false);
  const helpOpen = signal(false);
  const providerId = () => props.provider ?? "";
  const meta = () => providerMeta(providerId());
  const name = () => meta().displayName;
  const open = () => props.open && props.provider != null;

  function reset(): void {
    key.set("");
    shown.set(false);
    helpOpen.set(false);
  }

  function close(): void {
    reset();
    props.onClose();
  }

  function save(): void {
    const value = key().trim();
    if (value === "") {
      return;
    }
    props.onSave(value);
  }

  return (
    <Dialog
      open={open()}
      animation="fade"
      accessibilityLabel={`Use an API key for ${name()}`}
      onOpenChange={({ open: next }) => {
        if (!next) {
          close();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[500px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="api-key-sheet" class="gap-3 p-4">
        <View class="gap-1">
          <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
            {`Use an API key for ${name()}`}
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            For accounts billed by usage instead of a subscription.
          </Text>
        </View>

        <View class="gap-1.5">
          <Text class="text-[12px] font-medium text-fg-2">API key</Text>
          <View class="flex-row gap-1.5 items-center">
            <TextInput
              testID="api-key-input"
              value={key()}
              onChange={(value) => key.set(value)}
              masked={!shown()}
              autoCapitalize="none"
              autoCorrect={false}
              accessibilityLabel="API key"
              class="flex-1 font-mono"
            />
            <Button
              label={shown() ? "Hide" : "Show"}
              testID="api-key-toggle"
              onPress={() => shown.set(!shown())}
              class="w-16"
            />
          </View>
          <Button
            label="Where do I get a key?"
            variant="ghost"
            size="sm"
            testID="api-key-help-toggle"
            onPress={() => helpOpen.set(!helpOpen())}
            class="self-start"
          />
          <If when={helpOpen()}>
            <Text testID="api-key-help" class="text-[13px] leading-[18px] text-muted-foreground">
              {meta().apiKeyHelp}
            </Text>
          </If>
          <FieldError testID="api-key-error" message={props.error} />
        </View>

        <Text class="text-[12px] leading-[16px] text-fg-3">
          Stored in the macOS Keychain on this computer. Agents never see it; it is not written to logs.
        </Text>

        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="api-key-cancel"
            onPress={close}
            disabled={props.busy === true}
          />
          <Button
            label="Save key"
            variant="primary"
            testID="api-key-save"
            onPress={save}
            disabled={props.busy === true || key().trim() === ""}
            busy={props.busy === true}
          />
        </View>
      </View>
    </Dialog>
  );
}
