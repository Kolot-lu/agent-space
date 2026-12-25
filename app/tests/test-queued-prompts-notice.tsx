import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { deliveryNote } from "../src/features/workspace/delivery-note";
import { Composer } from "../src/ui";

/** The composer footer right after a message went into the running turn (steering). */
mount(() => {
  const draft = signal("");
  return (
    <Window id="main">
      <View class="flex-1 bg-background justify-end px-5 py-3">
        <Composer
          testID="notice-composer"
          value={draft()}
          onChange={(value) => draft.set(value)}
          onSend={() => undefined}
          working
          onStop={() => undefined}
          targetName="frontend"
          notice={deliveryNote({ type: "steered" }, "frontend")}
        />
      </View>
    </Window>
  );
});
