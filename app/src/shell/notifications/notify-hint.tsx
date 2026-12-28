import { Text } from "nsh";
import { Banner, Button } from "../../ui";
import type { NotifyHost } from "./host";

/** Shown the first time something waits for the user while the system could still ask. */
export function NotifyHint(props: { readonly host: NotifyHost; readonly waiting: number }) {
  return (
    <If when={props.waiting > 0 && props.host.offersToTurnOn()}>
      <Banner
        tone="info"
        testID="notify-hint"
        actions={
          <>
            <Button
              label="Turn on"
              size="sm"
              variant="primary"
              testID="notify-hint-on"
              onPress={() => props.host.answerHint(true)}
            />
            <Button
              label="Not now"
              size="sm"
              variant="ghost"
              testID="notify-hint-later"
              onPress={() => props.host.answerHint(false)}
            />
          </>
        }
      >
        <Text class="text-[13px] text-foreground">
          Turn on notifications? You will hear about questions while you work in another program.
        </Text>
      </Banner>
    </If>
  );
}
