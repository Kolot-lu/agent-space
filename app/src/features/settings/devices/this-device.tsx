import { Text, View } from "nsh";
import type { PairedClientDto, RemoteAuditDto } from "../../../generated";
import {
  AppDialog,
  Button,
  Chip,
  EmptyState,
  Panel,
  SegmentedControl,
  StatusPill,
} from "../../../ui";
import { FieldError } from "../field-error";
import type { AccessController } from "./access-controller";
import { formatCountdown, formatSince, permissionLabel } from "./devices-model";
import { Field } from "./field";

const PERMISSIONS = [
  { value: "full", label: "Full control" },
  { value: "view_only", label: "View only" },
] as const;

function CodeBlock(props: { readonly access: AccessController }) {
  const a = props.access;
  return (
    <If when={a.code()}>
      {(code) => (
        <View testID="pairing-code-block" class="gap-2 rounded-(--radius) bg-surface-2 p-3">
          <View class="flex-row items-center gap-3">
            <Text testID="pairing-code" class="text-[22px] leading-[28px] font-semibold tracking-wider text-foreground">
              {code().code}
            </Text>
            <Chip
              testID="pairing-countdown"
              mono
              icon="clock"
              label={`Expires in ${formatCountdown(code().expires_at, a.now())}`}
            />
            <Chip label={permissionLabel(code().permission)} icon={code().permission === "full" ? "key" : "eye"} />
          </View>
          <Text class="text-[12.5px] leading-[17px] text-muted-foreground">
            {`On the new device run kas pair, or paste this link into Add device. Check that the fingerprint matches: ${code().fingerprint}`}
          </Text>
          <Text testID="pairing-link" class="text-[12px] leading-[16px] text-fg-3">
            {code().link}
          </Text>
          <Text class="text-[12px] leading-[16px] text-fg-3">
            {`Device name: ${code().daemon_name}. The code works once.`}
          </Text>
        </View>
      )}
    </If>
  );
}

function PairedRow(props: { readonly client: PairedClientDto; readonly access: AccessController }) {
  const c = props.client;
  return (
    <View testID={`paired-client-${c.name}`} class="flex-row items-center gap-3 px-3 py-2.5 border-b border-border">
      <View class="flex-1 min-w-0">
        <Text class="text-[13px] leading-[18px] font-medium text-foreground">{c.name}</Text>
        <Text class="text-[12px] leading-[16px] text-fg-3">
          {`Added ${formatSince(c.created_at, props.access.now())} · ${
            c.last_seen == null ? "never connected" : `last seen ${formatSince(c.last_seen, props.access.now())}`
          }`}
        </Text>
      </View>
      <Chip label={permissionLabel(c.permission)} icon={c.permission === "full" ? "key" : "eye"} />
      <Button
        label="Revoke"
        size="sm"
        variant="dangerOutline"
        testID={`paired-revoke-${c.name}`}
        onPress={() => props.access.askRevoke(c)}
      />
    </View>
  );
}

function AuditRow(props: { readonly entry: RemoteAuditDto; readonly nowMs: number }) {
  return (
    <View testID="audit-row" class="flex-row items-center gap-3 px-3 py-2 border-b border-border">
      <Text class="flex-1 min-w-0 text-[13px] text-foreground">
        {`${props.entry.client_name} · ${props.entry.command}`}
      </Text>
      <StatusPill
        kind={props.entry.outcome === "ok" ? "done" : "failed"}
        label={props.entry.outcome === "ok" ? "OK" : "Error"}
      />
      <Text class="w-[80px] text-right text-[12px] text-fg-3">
        {formatSince(props.entry.at, props.nowMs)}
      </Text>
    </View>
  );
}

function RevokeDialog(props: { readonly access: AccessController; readonly client: PairedClientDto }) {
  const a = props.access;
  return (
    <AppDialog
      open
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Revoke access"
      onOpenChange={({ open }) => {
        if (!open) {
          a.askRevoke(null);
        }
      }}
      class="m-auto w-[460px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="revoke-client-dialog" class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          {`Revoke “${props.client.name}”?`}
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          It is disconnected now and cannot connect again until you pair it with a new code.
        </Text>
        <FieldError testID="revoke-client-error" message={a.revokeError()} />
        <View class="flex-row justify-end gap-2">
          <Button label="Cancel" testID="revoke-client-cancel" onPress={() => a.askRevoke(null)} />
          <Button
            label="Revoke access"
            variant="danger"
            testID="revoke-client-confirm"
            onPress={() => {
              void a.confirmRevoke();
            }}
          />
        </View>
      </View>
    </AppDialog>
  );
}

/** "This device": pair a new device, who has access, and the access log. */
export function ThisDevice(props: { readonly access: AccessController }) {
  const a = props.access;
  return (
    <View testID="this-device" class="gap-3">
      <View class="gap-1">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">This device</Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          Let another computer control agents here, see who has access and what they did.
        </Text>
      </View>
      <Panel class="gap-3 p-3.5">
        <Text class="text-[13px] font-semibold text-foreground">Pair a new device</Text>
        <View class="flex-row items-end gap-3 flex-wrap">
          {/* The control sets `self-start`; a wrapper puts it on the input baseline. */}
          <View class="self-end">
            <SegmentedControl<"full" | "view_only">
              options={PERMISSIONS}
              value={a.permission()}
              accessibilityLabel="Permission for the new device"
              testID="pair-permission"
              onChange={a.setPermission}
            />
          </View>
          <Field
            label="Name (optional)"
            testID="pair-name"
            value={a.name()}
            class="w-[200px]"
            onChange={a.setName}
          />
          <View class="self-end">
            <Button
              label="Create pairing code"
              variant="primary"
              testID="pair-create"
              busy={a.creating()}
              disabled={a.creating()}
              onPress={() => {
                void a.createCode();
              }}
            />
          </View>
        </View>
        <FieldError testID="pair-error" message={a.codeError()} />
        <CodeBlock access={a} />
      </Panel>
      <Panel class="overflow-hidden">
        <Text class="px-3 pt-3 pb-2 text-[13px] font-semibold text-foreground">Who has access</Text>
        <If
          when={a.clients().length > 0}
          else={
            <EmptyState testID="paired-empty" title="No paired devices" description="Create a pairing code to let another computer in." />
          }
        >
          <Each of={a.clients()} key={(c) => c.key}>
            {(client) => <PairedRow client={client()} access={a} />}
          </Each>
        </If>
      </Panel>
      <Panel class="overflow-hidden">
        <Text class="px-3 pt-3 pb-2 text-[13px] font-semibold text-foreground">Access log</Text>
        <If
          when={a.audit().length > 0}
          else={<EmptyState testID="audit-empty" title="Nothing yet" description="Commands from paired devices appear here." />}
        >
          <Each of={a.audit()} key={(e) => `${e.client_key}-${e.at}-${e.command}`}>
            {(entry) => <AuditRow entry={entry()} nowMs={a.now()} />}
          </Each>
          <If when={a.hasMoreAudit()}>
            <View class="p-2">
              <Button label="Show more" size="sm" testID="audit-more" onPress={() => void a.moreAudit()} />
            </View>
          </If>
        </If>
      </Panel>
      <FieldError testID="access-error" message={a.error()} />
      <If when={a.revoking()}>{(client) => <RevokeDialog access={a} client={client()} />}</If>
    </View>
  );
}
