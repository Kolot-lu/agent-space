import { ApiKeySheet } from "./api-key-sheet";
import type { ProviderSetupStore } from "./store";

export type StoreApiKeySheetProps = {
  readonly store: ProviderSetupStore;
  /** Provider the key is for; `null` keeps the sheet closed. */
  readonly provider: string | null;
  readonly onClose: () => void;
};

/** {@link ApiKeySheet} wired to the setup store: saves the key, closes on success. */
export function StoreApiKeySheet(props: StoreApiKeySheetProps) {
  const id = () => props.provider ?? "";
  async function save(key: string): Promise<void> {
    if ((await props.store.setApiKey(id(), key)) != null) {
      props.onClose();
    }
  }
  return (
    <ApiKeySheet
      open={props.provider != null}
      provider={props.provider}
      error={props.provider != null ? props.store.actionError()[id()] : null}
      busy={props.provider != null && props.store.busy()[id()] === "set_api_key"}
      onClose={props.onClose}
      onSave={(key) => void save(key)}
    />
  );
}
