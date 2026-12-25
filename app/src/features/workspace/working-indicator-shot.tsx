import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { AgentChatComposer } from "./agent-chat-composer";

/** The chat composer with the working indicator on (default) or off (`idle`). */
export function mountWorkingShot(idle: boolean): void {
  mount(() => (
    <Window id="main">
      <View class="flex-1 bg-background justify-end px-5 py-3">
        <AgentChatComposer
          draft=""
          onDraft={() => undefined}
          onSend={() => undefined}
          working={!idle}
          onStop={() => undefined}
        />
      </View>
    </Window>
  ));
}
