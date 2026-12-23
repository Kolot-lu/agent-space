import { View, cleanup, effect, signal, untracked } from "nsh";
import { AppDialog } from "../../ui";
import { StoreApiKeySheet } from "./store-api-key-sheet";
import { setupProviderIsReady } from "./card-state";
import { storeCardActions } from "./provider-lists";
import { ProviderCard } from "./provider-card";
import { providerMeta } from "./provider-meta";
import type { ProviderSetupStore } from "./store";

export type ProviderSignInDialogProps = {
  readonly open: boolean;
  readonly provider: string | null;
  readonly store: ProviderSetupStore;
  readonly onClose: () => void;
  /** Called once the provider reaches `ready` while the dialog is open. */
  readonly onReady?: (provider: string) => void;
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
};

/**
 * Sign-in sheet (design `AgentsSignIn`): the provider's setup card in a dialog,
 * so a blocked provider can be fixed without leaving the screen. Closes by itself
 * a moment after the provider becomes ready.
 */
export function ProviderSignInDialog(props: ProviderSignInDialogProps) {
  const apiKeyOpen = signal(false);
  const store = props.store;
  const id = () => props.provider ?? "";

  let closeTimer: ReturnType<typeof setTimeout> | null = null;
  function clearTimer(): void {
    if (closeTimer != null) {
      clearTimeout(closeTimer);
      closeTimer = null;
    }
  }
  cleanup(clearTimer);

  effect(() => {
    const provider = props.provider;
    const ready =
      props.open && provider != null && setupProviderIsReady(store.statusOf(provider));
    untracked(clearTimer);
    if (!ready || provider == null) {
      return;
    }
    closeTimer = setTimeout(() => {
      closeTimer = null;
      props.onReady?.(provider);
      props.onClose();
    }, 900);
  });

  function status() {
    return store.statusOf(id()) ?? { provider: id(), state: "not_installed" as const, found: [] };
  }

  return (
    <>
      <AppDialog
        open={props.open && props.provider != null}
        animation="fade"
        accessibilityLabel={`Sign in to ${providerMeta(id()).displayName}`}
        onOpenChange={({ open }) => {
          if (!open) {
            props.onClose();
          }
        }}
        class="m-auto w-[380px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
      >
        <View testID="provider-sign-in-dialog" class="p-0">
          <ProviderCard
            status={status()}
            {...storeCardActions(store, id(), () => apiKeyOpen.set(true))}
            testID={`sign-in-card-${id()}`}
            onManage={props.onClose}
            writeClipboard={props.writeClipboard}
          />
        </View>
      </AppDialog>
      <StoreApiKeySheet
        store={store}
        provider={apiKeyOpen() ? props.provider : null}
        onClose={() => apiKeyOpen.set(false)}
      />
    </>
  );
}
