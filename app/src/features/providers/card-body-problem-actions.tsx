import { View, signal } from "nsh";
import { Button } from "../../ui";
import { ConfirmBar, type Confirm } from "./confirm-bar";
import type { ProblemStep } from "./problem-fix";

/** Ways out of a problem card, the same on every page that shows it. */
export type ProblemRepairActions = {
  readonly onUpdate?: () => void;
  readonly onReinstall?: () => void;
  readonly onRemove?: () => void;
};

export type ProblemMoreProps = {
  readonly name: string;
  /** KAS installed the program, so KAS may replace or delete it. */
  readonly managed: boolean;
  /** The primary button already does this. */
  readonly primary: ProblemStep | null;
  readonly busy: boolean;
  readonly onInstall?: () => void;
  readonly repair: ProblemRepairActions;
  readonly testID: string;
};

/** Secondary actions of a problem card, so a wrong guess never leaves the user stuck. */
export function ProblemMore(props: ProblemMoreProps) {
  const confirm = signal<Confirm | null>(null);

  function run(kind: Confirm): void {
    confirm.set(null);
    (kind === "remove" ? props.repair.onRemove : props.repair.onReinstall)?.();
  }

  return (
    <>
      <If when={confirm() != null}>
        <ConfirmBar
          kind={confirm() ?? "remove"}
          name={props.name}
          onYes={() => run(confirm() ?? "remove")}
          onNo={() => confirm.set(null)}
          testID={props.testID}
        />
      </If>
      <If when={confirm() == null && props.managed}>
        <View class="flex-row flex-wrap items-center gap-1.5">
          <If when={props.primary !== "reinstall" && props.primary !== "install"}>
            <Button
              label="Update"
              size="sm"
              testID={`${props.testID}-update`}
              onPress={props.repair.onUpdate}
              disabled={props.busy}
            />
          </If>
          <If when={props.primary !== "reinstall"}>
            <Button
              label="Reinstall"
              size="sm"
              variant="ghost"
              testID={`${props.testID}-reinstall`}
              onPress={() => confirm.set("reinstall")}
              disabled={props.busy}
            />
          </If>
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
      <If when={confirm() == null && !props.managed && props.primary !== "install"}>
        <View class="flex-row flex-wrap items-center gap-1.5">
          <Button
            label="Install a KAS copy"
            size="sm"
            testID={`${props.testID}-install-copy`}
            onPress={props.onInstall}
            disabled={props.busy}
          />
        </View>
      </If>
    </>
  );
}
