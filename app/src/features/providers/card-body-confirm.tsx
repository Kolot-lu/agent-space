import { Button } from "../../ui";
import { ConfirmBar, type Confirm } from "./confirm-bar";

/** The pending confirmation of a card body; null while nothing waits for an answer. */
export type PendingConfirm = {
  (): Confirm | null;
  set: (value: Confirm | null) => void;
};

/** Asks "really?" while a confirmation is pending; `run` acts on a yes. */
export function PendingConfirmBar(props: {
  readonly confirm: PendingConfirm;
  readonly name: string;
  readonly testID: string;
  readonly run: (kind: Confirm) => void;
}) {
  return (
    <If when={props.confirm() != null}>
      <ConfirmBar
        kind={props.confirm() ?? "remove"}
        name={props.name}
        onYes={() => props.run(props.confirm() ?? "remove")}
        onNo={() => props.confirm.set(null)}
        testID={props.testID}
      />
    </If>
  );
}

/** Reinstall and Remove, each asking for a confirmation first. */
export function ReinstallButton(props: {
  readonly confirm: PendingConfirm;
  readonly busy: boolean;
  readonly testID: string;
}) {
  return (
    <Button
      label="Reinstall"
      size="sm"
      variant="ghost"
      testID={`${props.testID}-reinstall`}
      onPress={() => props.confirm.set("reinstall")}
      disabled={props.busy}
    />
  );
}

export function RemoveButton(props: {
  readonly confirm: PendingConfirm;
  readonly busy: boolean;
  readonly testID: string;
}) {
  return (
    <Button
      label="Remove"
      size="sm"
      variant="dangerOutline"
      testID={`${props.testID}-remove`}
      onPress={() => props.confirm.set("remove")}
      disabled={props.busy}
    />
  );
}
