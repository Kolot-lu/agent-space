import { Button, Chip } from "../../ui";
import type { BackgroundSession } from "./controller";
import { backgroundLabel } from "./model";

export type BackgroundStatusProps = {
  readonly background: Pick<BackgroundSession, "attached" | "service" | "startService">;
  /** Opens Settings › Resources, where the Background service card is. */
  readonly onOpen: () => void;
};

/**
 * Top bar status of the local KAS service: "Running in background since 14:02 · 2 agents" when
 * the app found it already running, or a Start button after the user stopped it.
 */
export function BackgroundStatus(props: BackgroundStatusProps) {
  const background = props.background;
  const stopped = () => {
    const state = background.service();
    return state === "stopped" || state === "starting";
  };
  return (
    <>
      <If when={stopped()}>
        <Button
          label="Start KAS service"
          icon="power"
          size="sm"
          class="flex-none"
          testID="background-start"
          busy={background.service() === "starting"}
          disabled={background.service() === "starting"}
          onPress={() => void background.startService()}
        />
      </If>
      <If when={!stopped() ? background.attached() : null}>
        {(attached) => (
          <Chip
            icon="moon"
            label={backgroundLabel(attached().sinceMs, attached().agents)}
            testID="background-status"
            tooltip="KAS kept running after the app closed. Manage it in Settings › Resources."
            onPress={props.onOpen}
          />
        )}
      </If>
    </>
  );
}
