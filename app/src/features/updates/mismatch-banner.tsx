import { Text, View } from "nsh";
import { Banner, Button } from "../../ui";
import { REMOTE_MISMATCH_TEXT, type MismatchController } from "./mismatch";

function DaemonOlderBanner(props: { readonly controller: MismatchController; readonly deviceName?: string }) {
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
        {`${props.deviceName ?? "This device"} runs ${older()?.daemon.daemon_version ?? ""}. Update it to continue.`}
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

/** Strip shown while a daemon and the app speak different protocols (`deviceName` for a remote one). */
export function MismatchBanner(props: { readonly controller: MismatchController; readonly deviceName?: string }) {
  const controller = props.controller;
  return (
    <>
      <If when={controller.state().kind === "daemon_older"}>
        <DaemonOlderBanner controller={controller} deviceName={props.deviceName} />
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

/**
 * A remote device whose daemon speaks another protocol: the maintenance session when the sidecar
 * relays it, else the plain "update it yourself" line.
 */
export function RemoteMismatchNote(props: { readonly deviceName: string; readonly controller?: MismatchController }) {
  const relayed = () => {
    const kind = props.controller?.state().kind;
    return kind === "daemon_older" || kind === "daemon_newer";
  };
  return (
    <If
      when={relayed()}
      else={
        <Banner tone="warn" testID="remote-mismatch">
          <Text class="text-[13px] leading-[18px] text-foreground">{`${props.deviceName}: ${REMOTE_MISMATCH_TEXT}`}</Text>
        </Banner>
      }
    >
      <MismatchBanner controller={props.controller!} deviceName={props.deviceName} />
    </If>
  );
}

/** Device-card part of the same flow: the text when there is no maintenance session, else the action. */
export function RemoteMismatchActions(props: { readonly deviceId: string; readonly controller?: MismatchController }) {
  const id = props.deviceId;
  const state = () => props.controller?.state();
  const older = () => {
    const current = state();
    return current?.kind === "daemon_older" ? current : null;
  };
  return (
    <>
      <If when={older() == null && state()?.kind !== "daemon_newer"}>
        <Text testID={`device-mismatch-${id}`} class="text-[12.5px] leading-[17px] text-s-wait">
          {REMOTE_MISMATCH_TEXT}
        </Text>
      </If>
      <If when={older()}>
        {(current) => (
          <View class="flex-row items-center gap-2 flex-wrap" testID={`device-mismatch-${id}`}>
            <Text class="flex-1 min-w-0 text-[12.5px] leading-[17px] text-s-wait">
              {`Daemon ${current().daemon.daemon_version} is older than this app.`}
            </Text>
            <Button
              label="Update daemon"
              size="sm"
              variant="primary"
              testID={`device-update-daemon-${id}`}
              disabled={current().working || current().offer?.available == null || current().offer?.can_install === false}
              busy={current().working}
              onPress={() => void props.controller?.updateDaemon()}
            />
            <If when={current().error}>
              {(message) => (
                <Text testID={`device-mismatch-error-${id}`} class="basis-full text-[12px] leading-[16px] text-destructive">
                  {message()}
                </Text>
              )}
            </If>
          </View>
        )}
      </If>
      <If when={state()?.kind === "daemon_newer"}>
        <View class="flex-row items-center gap-2 flex-wrap" testID={`device-mismatch-${id}`}>
          <Text class="flex-1 min-w-0 text-[12.5px] leading-[17px] text-s-wait">This daemon is newer than the app.</Text>
          <Button
            label="Update the app"
            size="sm"
            variant="primary"
            testID={`device-update-app-${id}`}
            onPress={() => void props.controller?.updateApp()}
          />
        </View>
      </If>
    </>
  );
}
