import { Text } from "nsh";

export type FieldErrorProps = {
  readonly testID: string;
  readonly message: string | null | undefined;
};

/**
 * Destructive inline error under a settings field or picker.
 */
export function FieldError(props: FieldErrorProps) {
  const message = () => props.message ?? null;
  return (
    <If when={message() != null && message() !== ""}>
      <Text testID={props.testID} class="text-[12px] leading-[16px] text-destructive">
        {message()}
      </Text>
    </If>
  );
}
