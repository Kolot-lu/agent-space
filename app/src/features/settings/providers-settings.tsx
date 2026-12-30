import { View } from "nsh";
import type { ProviderInfo } from "../../generated";
import { ProvidersScreen, type GitSetupStore, type ProviderSetupStore } from "../providers";

export { updateNoticeText } from "../providers";

export type ProvidersSettingsProps = {
  readonly store: ProviderSetupStore;
  /** Git detection, install and commit identity for the git card. */
  readonly gitSetup: GitSetupStore;
  readonly catalog?: readonly ProviderInfo[];
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
  /** Opens Settings › Diagnostics. */
  readonly onDiagnostics?: () => void;
};

/**
 * Settings › Providers, the one Providers page: AI provider cards with their full settings
 * actions, the coming-soon list and the tools.
 */
export function ProvidersSettings(props: ProvidersSettingsProps) {
  return (
    <View testID="providers-settings" class="flex-1 min-w-0 bg-background">
      <ProvidersScreen
        variant="page"
        store={props.store}
        gitSetup={props.gitSetup}
        catalog={props.catalog}
        writeClipboard={props.writeClipboard}
        onDiagnostics={props.onDiagnostics}
      />
    </View>
  );
}
