import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Command } from "../src/generated";
import { SAMPLE_AGENTS } from "../src/features/workspace";
import { AgentChatComposer } from "../src/features/workspace/agent-chat-composer";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

/** A composer with a pasted picture, whose send the test settles. */
function Harness() {
  const fake = createFakeWorkspaceClient((command: Command) =>
    command.type === "add_attachment"
      ? {
          type: "attachment",
          attachment: {
            id: "60000000-0000-4000-8000-000000000001",
            project_id: SAMPLE_AGENTS[0]!.project_id,
            name: command.name,
            mime: "image/png",
            size: 4,
            kind: "image",
            created_at: 1,
          },
        }
      : null,
  );
  let paste: ((bytes: Uint8Array, mime: string) => Promise<void>) | null = null;
  let settle: { ok: () => void; fail: () => void } | null = null;
  return (
    <View class="flex-1 bg-background justify-end px-5 py-3">
      <Button testID="files-add" label="Add picture" onPress={() => void paste?.(new Uint8Array([1, 2, 3, 4]), "image/png")} />
      <Button testID="files-ok" label="Deliver" onPress={() => settle?.ok()} />
      <Button testID="files-fail" label="Refuse" onPress={() => settle?.fail()} />
      <If when={fake.ready()}>
        <AgentChatComposer
          agent={SAMPLE_AGENTS[0]!}
          client={fake.client}
          onBindPasteImage={(add) => {
            paste = add;
          }}
          onSend={() =>
            new Promise<void>((ok, fail) => {
              settle = { ok: () => ok(), fail: () => fail(new Error("the agent did not start")) };
            })
          }
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
