import { Text, View } from "nsh";
import type { ProviderSetupStatus } from "../../generated";
import { Banner, Button } from "../../ui";
import { providerMeta } from "./provider-meta";

export type ProviderBlockedBannerProps = {
  readonly status: ProviderSetupStatus | null;
  readonly onSetup: () => void;
};

/**
 * Inline notice for a provider that cannot run agents yet, with the fix one press away
 * (design `AgentsSignIn`: "Claude Code needs sign-in" + Sign in).
 */
export function ProviderBlockedBanner(props: ProviderBlockedBannerProps) {
  const name = () => providerMeta(props.status?.provider ?? "").displayName;
  const signInOnly = () =>
    props.status?.state === "needs_sign_in" ||
    props.status?.state === "problem" ||
    props.status?.state === "signing_in";
  return (
    <Banner
      testID="provider-blocked-banner"
      tone="warn"
      icon="key"
      class="rounded-(--radius-panel) border"
      actions={
        <Button
          label={signInOnly() ? "Sign in" : "Set up"}
          variant="primary"
          size="sm"
          testID="provider-blocked-setup"
          onPress={props.onSetup}
        />
      }
    >
      <View class="gap-0.5">
        <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
          {signInOnly() ? `${name()} needs sign-in` : `${name()} isn't set up yet`}
        </Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {signInOnly()
            ? "Sign in here; nothing else to set up."
            : "Install and sign in right here; no terminal needed."}
        </Text>
      </View>
    </Banner>
  );
}
