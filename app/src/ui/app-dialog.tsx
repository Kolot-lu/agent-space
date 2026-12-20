import { split } from "nsh";
import { Dialog, type DialogProps } from "nsh/base";

export type AppDialogProps = DialogProps;

/**
 * Dialog or sheet with the theme `scrim` backdrop.
 * The image lightbox keeps its own `lightbox-scrim`.
 */
export function AppDialog(props: AppDialogProps) {
  const [own, rest] = split(props, ["children"]);
  return (
    <Dialog {...rest} backdropClass="bg-scrim">
      {own.children}
    </Dialog>
  );
}
