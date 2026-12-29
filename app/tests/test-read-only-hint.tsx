import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Command } from "../src/generated";
import { PermissionModeSelect } from "../src/features/permissions";
import { ComposerToolbar } from "../src/features/workspace/composer-toolbar";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const PROJECT = "11111111-1111-4111-8111-111111111111";

/** The mode selectors of a Cursor and a Claude agent, and of a coordinator still to start on Cursor. */
function Harness() {
  const cursor = { provider: "cursor", model: "gpt-5" };
  const claude = { provider: "claude", model: "opus" };
  const { client, ready } = createFakeWorkspaceClient((command: Command) =>
    command.type === "get_model_settings"
      ? {
          type: "model_settings",
          settings: { global: { coordinator: claude, worker: claude }, project: { coordinator: cursor, worker: claude }, roles: [] },
        }
      : null,
  );
  return (
    <View class="flex-1 bg-background gap-4 p-4">
      <PermissionModeSelect testID="cursor-mode" provider="cursor" value="manual" onChange={() => undefined} />
      <PermissionModeSelect testID="claude-mode" provider="claude" value="manual" onChange={() => undefined} />
      <If when={ready()}>
        <View class="flex-row">
          <ComposerToolbar client={client} projectId={PROJECT} onPendingMode={() => undefined} />
        </View>
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
