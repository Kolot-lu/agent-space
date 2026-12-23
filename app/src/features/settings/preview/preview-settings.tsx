import { Text, View, effect, signal } from "nsh";
import {
  errorMessage,
  getPreviewSettings,
  setPreviewSettings,
  type DaemonClient,
} from "../../../api";
import { Button, Panel, TextInput } from "../../../ui";
import { FieldError } from "../field-error";
import { SettingsPage } from "../settings-page";

export type PreviewSettingsProps = {
  readonly client: DaemonClient;
};

/**
 * Settings › Preview: the browser used for screenshots of agent servers.
 * Empty means the daemon looks for Chrome, Chromium or Edge by itself.
 */
export function PreviewSettings(props: PreviewSettingsProps) {
  const draft = signal("");
  const saved = signal<string | null>(null);
  const loaded = signal(false);
  const busy = signal(false);
  const error = signal<string | null>(null);

  const dirty = () => draft().trim() !== (saved() ?? "");

  async function persist(next: string | null): Promise<void> {
    busy.set(true);
    error.set(null);
    try {
      await setPreviewSettings(props.client, next);
      const stored = await getPreviewSettings(props.client);
      saved.set(stored);
      draft.set(stored ?? "");
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  effect(() => {
    const client = props.client;
    let alive = true;
    void getPreviewSettings(client)
      .then((value) => {
        if (alive) {
          saved.set(value);
          draft.set(value ?? "");
          loaded.set(true);
        }
      })
      .catch((err) => {
        if (alive) {
          error.set(errorMessage(err));
          loaded.set(true);
        }
      });
    return () => {
      alive = false;
    };
  });

  return (
    <SettingsPage
      testID="preview-settings"
      title="Preview"
      titleTestID="preview-settings-title"
      subtitle="How this device takes screenshots of the servers an agent starts."
    >
      <Panel class="p-4 gap-2">
        <Text class="text-[13px] font-semibold text-foreground">Browser path</Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          Chrome, Chromium or Edge binary used for screenshots. Leave it empty to find one
          automatically.
        </Text>
        <View class="flex-row items-center gap-2">
          <View class="flex-1 min-w-0">
            <TextInput
              testID="preview-browser-path"
              accessibilityLabel="Browser path"
              placeholder="Automatic"
              value={draft()}
              disabled={!loaded() || busy()}
              onChange={(value) => draft.set(value)}
              onSubmit={() => void persist(draft())}
            />
          </View>
          <Button
            label="Save"
            variant="primary"
            testID="preview-browser-save"
            disabled={!loaded() || busy() || !dirty()}
            onPress={() => void persist(draft())}
          />
          <Button
            label="Clear"
            testID="preview-browser-clear"
            disabled={!loaded() || busy() || (saved() == null && draft() === "")}
            onPress={() => void persist(null)}
          />
        </View>
        <Text testID="preview-browser-current" class="text-[12px] text-fg-3">
          {saved() == null ? "Saved: automatic" : `Saved: ${saved()}`}
        </Text>
        <FieldError testID="preview-browser-error" message={error()} />
      </Panel>
    </SettingsPage>
  );
}
