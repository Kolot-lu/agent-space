import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Button, Composer, type ComposerHandle } from "../src/ui";
import { LONG_PASTE_MIN_LINES } from "../src/ui/composer/paste";

const CODE_SAMPLE = "fn main() {\n  println!(\"hi\");\n  Ok(())\n}\n";
const LONG_SAMPLE = Array.from(
  { length: LONG_PASTE_MIN_LINES },
  (_, i) => `log line ${i}`,
).join("\n");

/**
 * Headless Composer harness: Markdown value, send/stop, smart paste via onReady.
 */
function Harness() {
  const draft = signal("");
  const sent = signal<string | null>(null);
  const stopped = signal(false);
  const working = signal(false);
  // Closure (not a signal): onReady runs during child render; buttons read this.
  let pasteHandle: ComposerHandle | null = null;

  return (
    <View testID="composer-harness" class="flex-1 bg-background p-4 gap-3">
      <Composer
        testID="harness-composer"
        sendTestID="harness-send"
        stopTestID="harness-stop"
        value={draft()}
        onChange={(value) => draft.set(value)}
        onSend={() => {
          sent.set(draft());
          draft.set("");
          working.set(true);
        }}
        working={working()}
        targetName="coordinator"
        onStop={() => {
          stopped.set(true);
          working.set(false);
        }}
        onReady={(api) => {
          pasteHandle = api;
        }}
        placeholder="Message…"
        accessibilityLabel="Harness composer"
      />
      <Text testID="harness-draft" class="text-[12px] text-fg-3">
        {`draft:${draft()}`}
      </Text>
      <Text testID="harness-sent" class="text-[12px] text-fg-3">
        {`sent:${sent() ?? ""}`}
      </Text>
      <Text testID="harness-stopped" class="text-[12px] text-fg-3">
        {`stopped:${stopped() ? "yes" : "no"}`}
      </Text>
      <View class="flex-row flex-wrap gap-2">
        <Button
          label="Set working"
          size="sm"
          testID="harness-set-working"
          onPress={() => working.set(true)}
        />
        <Button
          label="Smart code paste"
          size="sm"
          testID="harness-smart-code"
          onPress={() => {
            pasteHandle?.pasteSmart(CODE_SAMPLE);
          }}
        />
        <Button
          label="Smart long paste"
          size="sm"
          testID="harness-smart-long"
          onPress={() => {
            pasteHandle?.pasteSmart(LONG_SAMPLE);
          }}
        />
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main" title="Composer harness">
    <Harness />
  </Window>
));
