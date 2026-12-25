import { Text, View } from "nsh";
import { Chip } from "../../ui";
import { splitSecretMasks, type SecretMaskPart } from "./secret-mask";

/** Inline masked secret chips for agent output and command logs. */
export function SecretMaskLine(props: {
  readonly text: string | (() => string);
  readonly testID?: string;
  readonly class?: string;
  /** `page` follows the theme; `term` is for the always-dark terminal block. */
  readonly tone?: "page" | "term";
}) {
  const body = () =>
    typeof props.text === "function" ? props.text() : props.text;
  const parts = () => splitSecretMasks(body());
  return (
    <View
      testID={props.testID}
      class={["flex-row flex-wrap items-center gap-1", props.class ?? ""].join(" ")}
    >
      <Each of={parts()}>
        {(part) => <MaskPart part={part} tone={props.tone ?? "term"} />}
      </Each>
    </View>
  );
}

function MaskPart(props: {
  readonly part: () => SecretMaskPart;
  readonly tone: "page" | "term";
}) {
  const part = props.part;
  return (
    <If
      when={part().kind === "secret"}
      else={
        <Text
          class={`font-mono text-[12px] leading-[18px] ${props.tone === "page" ? "text-foreground" : "text-term-fg"}`}
        >
          {textOf(part())}
        </Text>
      }
    >
      <Chip label={`‹secret: ${nameOf(part())}›`} icon="key" mono />
    </If>
  );
}

function textOf(part: SecretMaskPart): string {
  return part.kind === "text" ? part.text : "";
}

function nameOf(part: SecretMaskPart): string {
  return part.kind === "secret" ? part.name : "";
}
