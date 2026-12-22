import { Text, View } from "nsh";
import { Field } from "./field";
import type { TransportDraft } from "./devices-model";

export type TransportFieldsProps = {
  readonly draft: () => TransportDraft;
  readonly edit: (patch: Partial<TransportDraft>) => void;
  /** Add device asks for the pairing code; Change connection does not. */
  readonly showCode: boolean;
  readonly disabled?: boolean;
  readonly prefix: string;
};

function CodeField(sub: { readonly of: TransportFieldsProps }) {
  const props = sub.of;
  return (
    <Field
      label="Pairing code"
      testID={`${props.prefix}-code`}
      value={props.draft().code}
      placeholder="XXXXX-XXXXX"
      hint="The code expires after 10 minutes and works once."
      disabled={props.disabled}
      onChange={(code) => props.edit({ code })}
    />
  );
}

function P2pFields(sub: { readonly of: TransportFieldsProps }) {
  const props = sub.of;
  const linked = () => props.draft().link.trim() !== "";
  return (
    <View class="gap-2.5">
      <Text class="text-[13px] leading-[18px] text-muted-foreground">
        On the server run kas pair, then paste the kas://pair link it prints, or enter the endpoint
        id and the code by hand.
      </Text>
      <Field
        label="Pairing link"
        testID={`${props.prefix}-link`}
        value={props.draft().link}
        placeholder="kas://pair?code=…"
        class="w-full"
        disabled={props.disabled}
        onChange={(link) => props.edit({ link })}
      />
      <Field
        label="Endpoint id"
        testID={`${props.prefix}-endpoint`}
        value={props.draft().endpointId}
        class="w-full"
        disabled={props.disabled}
        onChange={(endpointId) => props.edit({ endpointId })}
      />
      <Field
        label="Relay (optional)"
        testID={`${props.prefix}-relay`}
        value={props.draft().relay}
        placeholder="https://relay.example.invalid"
        class="w-full"
        disabled={props.disabled}
        onChange={(relay) => props.edit({ relay })}
      />
      <If when={props.showCode && !linked()}>
        <CodeField of={props} />
      </If>
    </View>
  );
}

function SshFields(sub: { readonly of: TransportFieldsProps }) {
  const props = sub.of;
  return (
    <View class="gap-2.5">
      <Text class="text-[13px] leading-[18px] text-muted-foreground">
        SSH needs a key or an SSH agent. Passwords are never asked for.
      </Text>
      <View class="flex-row gap-2.5">
        <Field
          label="User and host"
          testID={`${props.prefix}-ssh-target`}
          value={props.draft().sshTarget}
          placeholder="user@host"
          disabled={props.disabled}
          class="flex-1"
          onChange={(sshTarget) => props.edit({ sshTarget })}
        />
        <Field
          label="SSH port"
          testID={`${props.prefix}-ssh-port`}
          value={props.draft().sshPort}
          placeholder="22"
          disabled={props.disabled}
          class="w-[90px]"
          onChange={(sshPort) => props.edit({ sshPort })}
        />
      </View>
      <View class="flex-row gap-2.5">
        <Field
          label="Identity file (optional)"
          testID={`${props.prefix}-ssh-identity`}
          value={props.draft().sshIdentity}
          placeholder="~/.ssh/id_ed25519"
          disabled={props.disabled}
          class="flex-1"
          onChange={(sshIdentity) => props.edit({ sshIdentity })}
        />
        <Field
          label="Remote port"
          testID={`${props.prefix}-ssh-remote-port`}
          value={props.draft().sshRemotePort}
          disabled={props.disabled}
          class="w-[90px]"
          onChange={(sshRemotePort) => props.edit({ sshRemotePort })}
        />
      </View>
      <If when={props.showCode}>
        <CodeField of={props} />
      </If>
    </View>
  );
}

function VpnFields(sub: { readonly of: TransportFieldsProps }) {
  const props = sub.of;
  return (
    <View class="gap-2.5">
      <Text class="text-[13px] leading-[18px] text-muted-foreground">
        Use the address of a daemon on your network or VPN. A plain ws:// address is only accepted
        for private networks.
      </Text>
      <Field
        label="Address"
        testID={`${props.prefix}-url`}
        value={props.draft().url}
        placeholder="wss://10.0.0.2:7420"
        class="w-full"
        disabled={props.disabled}
        onChange={(url) => props.edit({ url })}
      />
      <If when={props.showCode}>
        <CodeField of={props} />
      </If>
    </View>
  );
}

/** Connection fields for the chosen method. */
export function TransportFields(props: TransportFieldsProps) {
  return (
    <View testID={`${props.prefix}-fields`} class="gap-2.5">
      <If when={props.draft().method === "p2p"}>
        <P2pFields of={props} />
      </If>
      <If when={props.draft().method === "ssh"}>
        <SshFields of={props} />
      </If>
      <If when={props.draft().method === "vpn"}>
        <VpnFields of={props} />
      </If>
    </View>
  );
}
