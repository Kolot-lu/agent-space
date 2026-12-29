import type { ProviderSetupStatus } from "../../generated";
import { adapterSize, formatAccountLabel } from "./card-state";
import { FoundBody } from "./card-body-found";
import {
  InstallingBody,
  NeedsAdapterBody,
  NotInstalledBody,
} from "./card-body-install";
import { ProblemBody } from "./card-body-problem";
import type { ProblemRepairActions } from "./card-body-problem-actions";
import { SettingsReadyBody, type ProviderSettingsActions } from "./card-body-settings";
import { ReadyBody } from "./card-body-ready";
import { NeedsSignInBody, SigningInBody } from "./card-body-sign-in";
import { providerMeta } from "./provider-meta";

export type ProviderCardBodyProps = {
  readonly status: ProviderSetupStatus;
  readonly models?: readonly string[];
  readonly busy?: boolean;
  readonly onInstall?: () => void;
  readonly onCancelInstall?: () => void;
  readonly onUseBinary?: (path: string) => void;
  readonly onSignIn?: () => void;
  readonly onApiKey?: () => void;
  readonly onReopen?: () => void;
  readonly onCancelSignIn?: () => void;
  readonly onManage?: () => void;
  /** Ways out of a problem card; the same on every page. */
  readonly repair?: ProblemRepairActions;
  /** Settings variant: management actions replace Manage on a ready card. */
  readonly settings?: ProviderSettingsActions;
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
  readonly testID: string;
};

/**
 * State-specific body for a setup {@link ProviderCard}.
 */
export function ProviderCardBody(props: ProviderCardBodyProps) {
  const status = props.status;
  const meta = providerMeta(status.provider);
  const state = status.state;
  const busy = props.busy === true;
  return (
    <>
      <If when={state === "not_installed"}>
        <NotInstalledBody
          plan={meta.plan}
          sizeHint={meta.sizeHint}
          sourceHint={meta.sourceHint}
          busy={busy}
          onInstall={props.onInstall}
          testID={props.testID}
        />
      </If>
      <If when={state === "installing"}>
        <InstallingBody
          progress={status.install}
          sizeHint={status.adapter_download != null ? adapterSize(status) : meta.sizeHint}
          sourceHint={status.adapter_download != null ? "github.com" : meta.sourceHint}
          busy={busy}
          onCancel={props.onCancelInstall}
          testID={props.testID}
        />
      </If>
      <If when={state === "found"}>
        <FoundBody
          name={meta.displayName}
          status={status}
          busy={busy}
          onUse={props.onUseBinary}
          onInstall={props.onInstall}
          testID={props.testID}
        />
      </If>
      <If when={state === "needs_sign_in"}>
        <NeedsSignInBody
          version={status.version}
          plan={meta.plan}
          busy={busy}
          onSignIn={props.onSignIn}
          onApiKey={props.onApiKey}
          testID={props.testID}
        />
      </If>
      <If when={state === "signing_in"}>
        <SigningInBody
          busy={busy}
          onReopen={props.onReopen}
          onCancel={props.onCancelSignIn}
          testID={props.testID}
        />
      </If>
      <If when={state === "ready" && props.settings != null}>
        <SettingsReadyBody
          name={meta.displayName}
          account={formatAccountLabel(status.account)}
          version={status.version}
          models={props.models ?? []}
          busy={busy}
          actions={props.settings ?? {}}
          testID={props.testID}
        />
      </If>
      <If when={state === "ready" && props.settings == null}>
        <ReadyBody
          account={formatAccountLabel(status.account)}
          models={props.models ?? []}
          onManage={props.onManage}
          testID={props.testID}
        />
      </If>
      <If when={state === "problem" && status.adapter_download != null}>
        <NeedsAdapterBody
          message={status.problem?.message ?? "KAS still has to download the adapter."}
          size={adapterSize(status)}
          busy={busy}
          onInstall={props.onInstall}
          testID={props.testID}
        />
      </If>
      <If when={state === "problem" && status.adapter_download == null}>
        <ProblemBody
          name={meta.displayName}
          message={status.problem?.message ?? "Something went wrong."}
          fix={status.problem?.fix}
          fixCommand={status.problem?.fix_command}
          found={status.found.map((row) => row.path)}
          binary={status.binary ?? undefined}
          busy={busy}
          actions={{
            onSignIn: props.onSignIn,
            onInstall: props.onInstall,
            onUseBinary: props.onUseBinary,
            repair: props.repair,
          }}
          writeClipboard={props.writeClipboard}
          testID={props.testID}
        />
      </If>
    </>
  );
}
