import { Text, View } from "nsh";
import type { PreviewServerDto } from "../../generated";
import { Badge, Button, Chip, Icon, Panel } from "../../ui";
import {
  addressLine,
  hasForwardError,
  hostPort,
  isPageServer,
  lastRunLabel,
  type AddressContext,
} from "./format";
import { Tip } from "./tip";

/** Forward controls of a row on a remote device. */
export type RowForwarding = {
  /** The open / close request is running. */
  readonly busy: boolean;
  /** Sidecar message of the last failed open / close. */
  readonly error?: string;
  readonly onForward: () => void;
  readonly onStop: () => void;
};

export type ServerRowProps = {
  readonly server: PreviewServerDto;
  readonly address: AddressContext;
  /** This client may only read: Screenshot is disabled. */
  readonly viewOnly: boolean;
  /** A shot of this server is being taken. */
  readonly busy: boolean;
  /** A shot of another server is being taken. */
  readonly locked: boolean;
  /** Daemon message of the last failed shot. */
  readonly error?: string;
  /** Remote rows only; omitted on this device. */
  readonly forwarding?: RowForwarding;
  readonly onOpen: () => void;
  readonly onCopy: () => void;
  readonly onShot: () => void;
};

const VIEW_ONLY_HINT = "This device is view only. Screenshots need full control.";
const FORWARD_VIEW_ONLY_HINT = "View-only device: forwarding needs Full control";

/**
 * One detected server (design `Servers · detected` row): label, Up / Stopped,
 * address, command, and the Open / Copy address / Screenshot actions of an Up server.
 */
export function ServerRow(props: ServerRowProps) {
  const up = () => props.server.state === "up";
  const page = () => isPageServer(props.server);
  const id = () => `preview-server-${props.server.port}`;
  const forward = () => props.address.forward;
  const forwardOpen = () => forward()?.state === "open";
  const forwarded = () => forwardOpen() || forward()?.state === "opening";
  const canForward = () => props.forwarding != null && page();
  const address = () =>
    up() || (canForward() && forwarded())
      ? addressLine(props.server, props.address)
      : `${hostPort(props.server, props.address)} · ${lastRunLabel(props.server)}`;
  return (
    <Panel testID={id()} class="px-2.5 py-2 gap-0.5">
      <View class="flex-row items-center gap-1.5">
        <Icon
          name={props.server.kind === "database" ? "database" : "external"}
          size={12}
          color={up() ? "accent" : "fg-3"}
          decorative
        />
        <Text
          testID={`${id()}-label`}
          class="flex-1 min-w-0 text-[13px] font-semibold text-foreground"
        >
          {props.server.label}
        </Text>
        <If when={props.server.shared}>
          <Chip testID={`${id()}-shared`} label="shared" tooltip="Another agent matches this server too." />
        </If>
        <Badge
          testID={`${id()}-state`}
          status={up() ? "done" : "idle"}
          label={up() ? "Up" : "Stopped"}
        />
      </View>
      <Text
        testID={`${id()}-address`}
        class={`font-mono text-[12px] ${hasForwardError(props.address) ? "text-destructive" : "text-fg-3"}`}
      >
        {address()}
      </Text>
      <Text testID={`${id()}-command`} class="font-mono text-[11px] text-fg-3">
        {props.server.command}
      </Text>
      <If when={up() || (canForward() && forwardOpen())}>
        <View class="flex-row flex-wrap items-center gap-1.5 pt-1">
          <If when={(!props.address.remote && page()) || forwardOpen()}>
            <Button label="Open" size="sm" testID={`${id()}-open`} onPress={props.onOpen} />
          </If>
          <Button label="Copy address" size="sm" testID={`${id()}-copy`} onPress={props.onCopy} />
          <If when={canForward() && up() && !forwarded()}>
            <Tip text={props.viewOnly ? FORWARD_VIEW_ONLY_HINT : undefined}>
              <Button
                label={props.forwarding?.busy === true ? "Forwarding…" : "Forward"}
                size="sm"
                testID={`${id()}-forward`}
                disabled={props.viewOnly}
                busy={props.forwarding?.busy === true}
                onPress={() => props.forwarding?.onForward()}
              />
            </Tip>
          </If>
          <If when={canForward() && forwarded()}>
            <Button
              label="Stop forwarding"
              size="sm"
              testID={`${id()}-stop-forward`}
              busy={props.forwarding?.busy === true}
              onPress={() => props.forwarding?.onStop()}
            />
          </If>
          <If when={page()}>
            <Tip text={props.viewOnly ? VIEW_ONLY_HINT : undefined}>
              <Button
                label={props.busy ? "Taking screenshot…" : "Screenshot"}
                size="sm"
                testID={`${id()}-shot`}
                disabled={props.viewOnly || props.locked}
                busy={props.busy}
                onPress={props.onShot}
              />
            </Tip>
          </If>
        </View>
      </If>
      <If when={props.forwarding?.error != null && props.forwarding.error !== ""}>
        <Text testID={`${id()}-forward-error`} class="text-[12px] leading-[16px] text-destructive pt-1">
          {props.forwarding?.error}
        </Text>
      </If>
      <If when={props.error != null && props.error !== ""}>
        <Text testID={`${id()}-error`} class="text-[12px] leading-[16px] text-destructive pt-1">
          {props.error}
        </Text>
      </If>
    </Panel>
  );
}
