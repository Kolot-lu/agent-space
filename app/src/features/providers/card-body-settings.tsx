import { Text, View, signal } from "nsh";
import { Button } from "../../ui";
import { ReadySummary } from "./card-body-ready";

/** Management actions of a ready provider (Settings › Providers). */
export type ProviderSettingsActions = {
  readonly onUpdate?: () => void;
  readonly onSwitchAccount?: () => void;
  readonly onSignOut?: () => void;
  readonly onReinstall?: () => void;
  readonly onRemove?: () => void;
};

export type SettingsReadyBodyProps = {
  readonly name: string;
  readonly account: string;
  readonly version?: string;
  readonly models: readonly string[];
  readonly busy: boolean;
  readonly actions: ProviderSettingsActions;
  readonly testID: string;
};

type Confirm = "sign_out" | "reinstall" | "remove";

const CONFIRM_COPY: Record<Confirm, { readonly text: (name: string) => string; readonly label: string }> = {
  sign_out: {
    text: (name) => `Sign out of ${name}? Agents using it pause until you sign in again.`,
    label: "Sign out",
  },
  reinstall: {
    text: (name) => `Reinstall ${name}? The app-managed copy is replaced; your sign-in stays.`,
    label: "Reinstall",
  },
  remove: {
    text: (name) => `Remove ${name} from this computer? You can install it again later.`,
    label: "Remove",
  },
};

/** `ready` card body, settings variant: account, models, version and management actions. */
export function SettingsReadyBody(props: SettingsReadyBodyProps) {
  const confirm = signal<Confirm | null>(null);

  function run(kind: Confirm): void {
    confirm.set(null);
    const actions = props.actions;
    const handler =
      kind === "sign_out" ? actions.onSignOut : kind === "reinstall" ? actions.onReinstall : actions.onRemove;
    handler?.();
  }

  return (
    <View class="flex-1 gap-3 justify-between">
      <ReadySummary
        account={props.account}
        version={props.version}
        models={props.models}
        testID={props.testID}
        modelsHint={false}
      />

      <If when={confirm() != null}>
        <View testID={`${props.testID}-confirm`} class="gap-2">
          <Text class="text-[13px] leading-[18px] text-foreground">
            {confirm() != null ? CONFIRM_COPY[confirm()!].text(props.name) : ""}
          </Text>
          <View class="flex-row gap-1.5">
            <Button
              label={confirm() != null ? CONFIRM_COPY[confirm()!].label : ""}
              size="sm"
              variant={confirm() === "sign_out" ? "default" : "danger"}
              testID={`${props.testID}-confirm-yes`}
              onPress={() => run(confirm()!)}
            />
            <Button
              label="Cancel"
              size="sm"
              variant="ghost"
              testID={`${props.testID}-confirm-no`}
              onPress={() => confirm.set(null)}
            />
          </View>
        </View>
      </If>

      <If when={confirm() == null}>
        <View class="flex-row flex-wrap items-center gap-1.5">
          <Button
            label="Update"
            size="sm"
            variant="primary"
            testID={`${props.testID}-update`}
            onPress={props.actions.onUpdate}
            disabled={props.busy}
          />
          <Button
            label="Switch account"
            size="sm"
            testID={`${props.testID}-switch`}
            onPress={props.actions.onSwitchAccount}
            disabled={props.busy}
          />
          <Button
            label="Sign out"
            size="sm"
            testID={`${props.testID}-sign-out`}
            onPress={() => confirm.set("sign_out")}
            disabled={props.busy}
          />
          <View class="flex-1" />
          <Button
            label="Reinstall"
            size="sm"
            variant="ghost"
            testID={`${props.testID}-reinstall`}
            onPress={() => confirm.set("reinstall")}
            disabled={props.busy}
          />
          <Button
            label="Remove"
            size="sm"
            variant="dangerOutline"
            testID={`${props.testID}-remove`}
            onPress={() => confirm.set("remove")}
            disabled={props.busy}
          />
        </View>
      </If>
    </View>
  );
}
