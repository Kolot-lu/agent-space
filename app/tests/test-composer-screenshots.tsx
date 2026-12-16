import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Button, Composer, type ComposerHandle } from "../src/ui";
import { LONG_PASTE_MIN_LINES } from "../src/ui/composer/paste";

const MARKDOWN_SAMPLE = `Please fix **bold** and \`inline\`.

- list item

\`\`\`ts
const x = 1;
\`\`\`
`;

const CODE_SAMPLE = `FAIL src/checkout/total.test.ts
  ● total › shows VAT as a separate line
    Expected: "VAT 20%"
    Received: undefined
`;

const LONG_SAMPLE = Array.from(
  { length: LONG_PASTE_MIN_LINES },
  (_, i) => `2026-12-16T10:00:00Z INFO line ${i}`,
).join("\n");

/**
 * Visual review fixture for Composer (driven by screenshot tests).
 */
function Harness() {
  const draft = signal("");
  const working = signal(false);
  let pasteHandle: ComposerHandle | null = null;

  return (
    <View testID="composer-shots-root" class="flex-1 bg-background p-6 gap-3">
      <View class="max-w-[640px]">
        <Composer
          testID="shot-composer"
          sendTestID="shot-send"
          stopTestID="shot-stop"
          value={draft()}
          onChange={(value) => draft.set(value)}
          onSend={() => undefined}
          working={working()}
          targetName="coordinator"
          onStop={() => working.set(false)}
          onReady={(api) => {
            pasteHandle = api;
          }}
          placeholder="Message the coordinator…"
          accessibilityLabel="Composer screenshot"
          maxHeight={280}
        />
      </View>
      <View class="flex-row flex-wrap gap-2">
        <Button
          label="Load markdown"
          size="sm"
          testID="shot-load-markdown"
          onPress={() => draft.set(MARKDOWN_SAMPLE)}
        />
        <Button
          label="Smart code paste"
          size="sm"
          testID="shot-smart-code"
          onPress={() => {
            pasteHandle?.pasteSmart(CODE_SAMPLE);
          }}
        />
        <Button
          label="Smart long paste"
          size="sm"
          testID="shot-smart-long"
          onPress={() => {
            pasteHandle?.pasteSmart(LONG_SAMPLE);
          }}
        />
        <Button
          label="Set working"
          size="sm"
          testID="shot-set-working"
          onPress={() => working.set(true)}
        />
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main" title="Composer screenshots">
    <View style={{ width: 720, height: 560 }}>
      <Harness />
    </View>
  </Window>
));
