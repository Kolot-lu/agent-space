import { Clipboard, Text, View, signal } from "nsh";
import type { ProviderCheck, ToolCheck } from "../../generated";
import { Badge, Button, ProviderLogo } from "../../ui";
import { installedLabel, problemSummary, signedInLabel } from "./status";

export type DoctorRowKind = "provider" | "tool";

export type DoctorRowProps = {
  readonly kind: DoctorRowKind;
  readonly name: string;
  readonly displayName?: string;
  readonly installed: boolean;
  readonly loggedIn?: boolean;
  readonly version?: string;
  readonly problems: readonly string[];
  readonly fixHint?: string;
  readonly testID?: string;
  /** Injected for tests; defaults to Clipboard.writeText. */
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
};

/**
 * One Doctor checklist row: name, status badges, version, copyable fix.
 */
export function DoctorRow(props: DoctorRowProps) {
  const copied = signal(false);
  const hasFix = props.fixHint != null && props.fixHint !== "";
  const write = props.writeClipboard ?? ((text: string) => Clipboard.writeText(text));
  const fixText =
    props.kind === "provider"
      ? problemSummary({
          provider: props.name,
          installed: props.installed,
          version: props.version,
          logged_in: props.loggedIn,
          problems: [...props.problems],
          fix_hint: props.fixHint,
        })
      : props.installed
        ? "Ready"
        : "Not installed";

  async function copyFix(): Promise<void> {
    const hint = props.fixHint;
    if (hint == null || hint === "") {
      return;
    }
    const result = await write(hint);
    if (result === "written" || result === "requested") {
      copied.set(true);
    }
  }

  return (
    <View
      testID={props.testID}
      class="flex-row items-center gap-3 px-3 py-2.5 border-b border-border min-h-[44px]"
    >
      <View class="w-[22%] flex-row items-center gap-2.5 min-w-0">
        <If when={props.kind === "provider"}>
          <ProviderLogo
            provider={props.name}
            size={20}
            displayName={props.displayName ?? props.name}
          />
        </If>
        <View class="flex-1 gap-0.5 min-w-0">
          <Text class="text-[13px] leading-[18px] font-medium text-foreground truncate">
            {props.displayName ?? props.name}
          </Text>
          <Text class="text-[11px] leading-[14px] text-fg-3 font-mono truncate">{props.name}</Text>
        </View>
      </View>
      <View class="w-[12%]">
        <Badge
          status={props.installed ? "done" : "failed"}
          label={installedLabel(props.installed)}
          testID={props.testID != null ? `${props.testID}-installed` : undefined}
        />
      </View>
      <View class="w-[12%]">
        <SignedInCell kind={props.kind} loggedIn={props.loggedIn} testID={props.testID} />
      </View>
      <View class="w-[12%] min-w-0">
        <Text class="text-[12px] leading-[16px] text-foreground font-mono truncate">
          {props.version ?? "—"}
        </Text>
      </View>
      <View class="flex-1 min-w-0 flex-row items-center gap-2">
        <If when={hasFix}>
          <Text
            testID={props.testID != null ? `${props.testID}-fix` : undefined}
            class="flex-1 text-[12px] leading-[16px] text-foreground font-mono truncate"
          >
            {props.fixHint}
          </Text>
          <Button
            label={copied() ? "Copied" : "Copy"}
            size="sm"
            testID={props.testID != null ? `${props.testID}-copy` : undefined}
            accessibilityLabel={`Copy fix command for ${props.name}`}
            onPress={() => {
              void copyFix();
            }}
          />
        </If>
        <If when={!hasFix}>
          <Text
            testID={props.testID != null ? `${props.testID}-fix` : undefined}
            class="text-[12px] leading-[16px] text-muted-foreground truncate"
          >
            {fixText}
          </Text>
        </If>
      </View>
    </View>
  );
}

function SignedInCell(props: {
  readonly kind: DoctorRowKind;
  readonly loggedIn?: boolean;
  readonly testID?: string;
}) {
  if (props.kind === "tool") {
    return <Text class="text-[12px] text-fg-3">{signedInLabel(undefined, true)}</Text>;
  }
  if (props.loggedIn === undefined) {
    return <Text class="text-[12px] text-fg-3">—</Text>;
  }
  return (
    <Badge
      status={props.loggedIn ? "done" : "failed"}
      label={signedInLabel(props.loggedIn, false)}
      testID={props.testID != null ? `${props.testID}-signed-in` : undefined}
    />
  );
}

/** Adapt a {@link ProviderCheck} into row props. */
export function providerRowProps(
  check: ProviderCheck,
  displayName?: string,
): Omit<DoctorRowProps, "writeClipboard"> {
  return {
    kind: "provider",
    name: check.provider,
    displayName,
    installed: check.installed,
    loggedIn: check.logged_in,
    version: check.version,
    problems: check.problems,
    fixHint: check.fix_hint,
    testID: `doctor-provider-${check.provider}`,
  };
}

/** Adapt a {@link ToolCheck} into row props. */
export function toolRowProps(check: ToolCheck): Omit<DoctorRowProps, "writeClipboard"> {
  return {
    kind: "tool",
    name: check.name,
    installed: check.installed,
    version: check.version,
    problems: [],
    fixHint: check.fix_hint,
    testID: `doctor-tool-${check.name}`,
  };
}
