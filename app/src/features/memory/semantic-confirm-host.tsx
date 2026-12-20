import type { SemanticSearchController } from "./controller";
import { SemanticConfirmDialog } from "./semantic-confirm";

/**
 * Confirm dialog bound to the semantic-search controller.
 */
export function SemanticConfirmHost(props: {
  readonly controller: SemanticSearchController;
}) {
  const controller = props.controller;
  return (
    <SemanticConfirmDialog
      open={controller.confirmOpen()}
      model={controller.model()}
      busy={controller.busy()}
      onClose={() => controller.closeConfirm()}
      onConfirm={() => {
        void controller.turnOn();
      }}
    />
  );
}
