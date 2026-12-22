import { Text, View, signal, type JSX } from "nsh";
import {
  Banner,
  Button,
  Chip,
  Icon,
  Panel,
  SelectField,
  StatusPill,
  TextInput,
} from "../../../ui";
import type { ForgeKindDto } from "../../../generated";
import type { IntegrationsController } from "./integrations-controller";
import {
  DEFAULT_API_BASE,
  KIND_LABEL,
  missingScope,
} from "./integrations-model";

export type ProviderCardProps = {
  readonly kind: ForgeKindDto;
  readonly controller: IntegrationsController;
  /** Opens the project Secrets screen to store a token. */
  readonly onOpenSecrets?: () => void;
};

/** One code host: connected summary, or the connect form. */
export function ProviderCard(props: ProviderCardProps) {
  const { kind, controller } = props;
  const connection = () => controller.view()?.settings.connection;
  const connected = () => connection()?.kind === kind;
  const changing = signal(false);
  const secret = signal<string | null>(null);
  const apiBase = signal(DEFAULT_API_BASE[kind]);
  const label = KIND_LABEL[kind];
  const tokenName = () =>
    controller.secrets().find((item) => item.id === connection()?.token)?.name ??
    "token";
  const missing = () => missingScope(kind, controller.scopes());
  const submit = async (): Promise<void> => {
    const chosen = secret();
    if (chosen == null) {
      return;
    }
    const base = connected() && changing()
      ? (connection()?.api_base ?? apiBase())
      : apiBase();
    if (await controller.connect(kind, base, chosen)) {
      changing.set(false);
      secret.set(null);
    }
  };
  const form = () => !connected() || changing();
  return (
    <Panel testID={`integrations-card-${kind}`} class="flex-1 min-w-[300px] p-3.5 gap-2.5">
      <View class="flex-row items-center gap-2">
        <Icon name="branch" size={16} color="fg-2" decorative />
        <Text class="flex-1 text-[14px] font-semibold text-foreground">{label}</Text>
        <StatusPill
          testID={`integrations-status-${kind}`}
          kind={connected() ? "done" : "idle"}
          label={connected() ? "Connected" : "Not connected"}
        />
      </View>
      <If when={connected()}>
        <View testID={`integrations-summary-${kind}`} class="gap-1.5">
          <Row term="Account">
            <Text class="text-[13px] text-foreground">
              {connection()?.account ?? "Unverified"}
            </Text>
          </Row>
          <Row term="Token">
            <Chip label={tokenName()} icon="key" testID={`integrations-token-${kind}`} />
            <Text class="text-[12px] text-fg-3">
              {controller.scopes() == null
                ? "from Secrets"
                : `from Secrets · ${controller.scopes()!.join(", ") || "no scopes reported"}`}
            </Text>
          </Row>
        </View>
        <If when={missing() != null}>
          <Banner tone="warn" testID={`integrations-scopes-${kind}`}>
            <Text class="text-[12.5px] text-foreground">
              {`The token lacks the "${missing()}" scope. Store a token with it and change the token.`}
            </Text>
          </Banner>
        </If>
      </If>
      <If when={form()}>
        <View class="gap-2" testID={`integrations-form-${kind}`}>
          <If when={controller.secrets().length > 0}>
            <SelectField
              label="Token from Secrets"
              testID={`integrations-secret-${kind}`}
              value={secret()}
              placeholder="Choose a secret…"
              options={controller.secrets().map((item) => ({
                value: item.id,
                label: item.name,
              }))}
              onChange={secret.set}
            />
          </If>
          <If when={controller.secrets().length === 0}>
            <Text testID={`integrations-no-secrets-${kind}`} class="text-[12.5px] text-muted-foreground">
              No secrets stored yet. Store the token first, then pick it here.
            </Text>
          </If>
          <Button
            label="Store a new secret"
            icon="key"
            size="sm"
            variant="ghost"
            testID={`integrations-new-secret-${kind}`}
            onPress={() => props.onOpenSecrets?.()}
            class="self-start"
          />
          <If when={kind === "gitlab" && !connected()}>
            <View class="gap-1">
              <Text class="text-[12px] text-fg-3">API base URL (self-hosted GitLab)</Text>
              <TextInput
                testID="integrations-api-base"
                accessibilityLabel="API base URL"
                value={apiBase()}
                onChange={apiBase.set}
              />
            </View>
          </If>
        </View>
      </If>
      <If when={controller.actionError() != null && form()}>
        <Text testID={`integrations-error-${kind}`} class="text-[12.5px] text-destructive">
          {controller.actionError() ?? ""}
        </Text>
      </If>
      <View class="flex-row gap-1.5">
        <If when={form()}>
          <Button
            label={controller.connecting() ? "Connecting…" : changing() ? "Save token" : `Connect ${label}`}
            size="sm"
            variant="primary"
            disabled={secret() == null || controller.connecting()}
            testID={`integrations-connect-${kind}`}
            onPress={() => {
              void submit();
            }}
          />
        </If>
        <If when={connected() && !changing()}>
          <Button
            label="Change token"
            size="sm"
            testID={`integrations-change-${kind}`}
            onPress={() => changing.set(true)}
          />
          <Button
            label="Disconnect"
            size="sm"
            variant="dangerOutline"
            testID={`integrations-disconnect-${kind}`}
            onPress={() => {
              void controller.disconnect();
            }}
          />
        </If>
        <If when={changing()}>
          <Button
            label="Cancel"
            size="sm"
            variant="ghost"
            testID={`integrations-cancel-${kind}`}
            onPress={() => changing.set(false)}
          />
        </If>
      </View>
    </Panel>
  );
}

function Row(props: { readonly term: string; readonly children: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-2">
      <Text class="w-[64px] text-[12px] text-fg-3">{props.term}</Text>
      <View class="flex-1 flex-row items-center gap-2 flex-wrap">
        {props.children}
      </View>
    </View>
  );
}
