import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { sampleAgent } from "../src/api/sample-agent";
import { createFakeDevice } from "../src/shell/devices/fake-device";
import { ComposerToolbar } from "../src/features/workspace/composer-toolbar";
import { Composer, type SuggestionSources } from "../src/ui";

const FILES = [
  "src/checkout/FreeShipping.tsx",
  "src/i18n/fr.json",
  "src/ui/composer/composer.tsx",
  "src/api/my_file_v2.ts",
];

const SOURCES: SuggestionSources = {
  agents: () => [
    { id: "a1", name: "frontend", status: "waiting for permission" },
    { id: "a2", name: "backend", status: "running" },
  ],
  searchFiles: async (query) =>
    FILES.filter((path) => path.toLowerCase().includes(query.toLowerCase())),
  commands: () => [
    { name: "status", description: "Where the project stands right now" },
    { name: "plan", description: "Show or change the plan" },
    { name: "review", description: "Open the next report to review" },
  ],
};

/** Composer with `@` / `/` sources and the model, effort and permission chips. */
function Harness() {
  const draft = signal("");
  const mode = signal<"manual" | "accept_edits" | "auto">("manual");
  const agentOf = () =>
    sampleAgent({
      model: { provider: "claude", model: "opus", reasoning_effort: "high" },
      permission_mode: mode(),
    });
  const fake = createFakeDevice({
    answer: (command) => {
      if (command.type === "set_permission_mode") {
        mode.set(command.mode);
        return { type: "agent", agent: agentOf() };
      }
      return { type: "done" };
    },
  });
  fake.client.start();
  setTimeout(() => fake.welcome(), 0);
  return (
    <View class="flex-1 bg-background p-4 justify-end gap-3">
      <Composer
        testID="shot-composer"
        value={draft()}
        onChange={(value) => draft.set(value)}
        onSend={() => undefined}
        targetName="coordinator"
        suggestions={SOURCES}
        toolbar={
          <ComposerToolbar
            agent={agentOf()}
            client={fake.client}
          />
        }
      />
      <Text testID="shot-draft" class="text-[12px] text-fg-3">
        {`draft:${draft()}`}
      </Text>
    </View>
  );
}

mount(() => (
  <Window id="composer-suggest">
    <Harness />
  </Window>
));
