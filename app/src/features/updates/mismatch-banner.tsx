import { Text } from "nsh";
import { Banner, Button } from "../../ui";
import { REMOTE_MISMATCH_TEXT, type MismatchController } from "./mismatch";

function DaemonOlderBanner(props: { readonly controller: MismatchController }) {
  const controller = props.controller;
  const older = () => {
    const state = controller.state();
    return state.kind === "daemon_older" ? state : null;
  };
  const offer = () => older()?.offer ?? null;
  return (
    <Banner
      tone="warn"
      testID="mismatch-banner"
      actions={
        <Button
          label="Update daemon"
          size="sm"
          variant="primary"
          testID="mismatch-update-daemon"
          disabled={older()?.working === true || offer()?.available == null || offer()?.can_install === false}
          busy={older()?.working === true}
          onPress={() => void controller.updateDaemon()}
        />
      }
    >
      <Text testID="mismatch-title" class="text-[13px] leading-[18px] font-semibold text-foreground">
        {`This device runs ${older()?.daemon.daemon_version ?? ""}. Update it to continue.`}
      </Text>
      <If when={offer()?.can_install === false}>
        <Text testID="mismatch-reason" class="text-[12px] leading-[16px] text-muted-foreground">
          {offer()?.reason ?? "This build cannot update itself."}
        </Text>
      </If>
      <If when={offer() != null && offer()?.available == null}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">No newer version was found.</Text>
      </If>
      <If when={older()?.error}>
        {(message) => (
          <Text testID="mismatch-error" class="text-[12px] leading-[16px] text-destructive">{message()}</Text>
        )}
      </If>
    </Banner>
  );
}

/** Strip shown while the local daemon and the app speak different protocols. */
export function MismatchBanner(props: { readonly controller: MismatchController }) {
  const controller = props.controller;
  return (
    <>
      <If when={controller.state().kind === "daemon_older"}>
        <DaemonOlderBanner controller={controller} />
      </If>
      <If when={controller.state().kind === "daemon_newer"}>
        <Banner
          tone="warn"
          testID="mismatch-banner"
          actions={
            <Button
              label="Update the app"
              size="sm"
              variant="primary"
              testID="mismatch-update-app"
              onPress={() => void controller.updateApp()}
            />
          }
        >
          <Text testID="mismatch-title" class="text-[13px] leading-[18px] font-semibold text-foreground">
            Update the app to continue.
          </Text>
        </Banner>
      </If>
    </>
  );
}

/** Line for a remote device whose daemon speaks another protocol (no maintenance session there yet). */
export function RemoteMismatchNote(props: { readonly deviceName: string }) {
  return (
    <Banner tone="warn" testID="remote-mismatch">
      <Text class="text-[13px] leading-[18px] text-foreground">{`${props.deviceName}: ${REMOTE_MISMATCH_TEXT}`}</Text>
    </Banner>
  );
}
