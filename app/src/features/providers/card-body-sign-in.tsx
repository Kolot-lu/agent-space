import { Text, View } from "nsh";
import { Button, Icon } from "../../ui";

export type NeedsSignInBodyProps = {
  readonly version?: string;
  readonly plan: string;
  readonly busy: boolean;
  readonly onSignIn?: () => void;
  readonly onApiKey?: () => void;
  readonly testID: string;
};

/** `needs_sign_in` card body: Sign in + API key link. */
export function NeedsSignInBody(props: NeedsSignInBodyProps) {
  const version = props.version ?? "installed";
  return (
    <View class="flex-1 gap-3 justify-between">
      <View class="gap-1.5">
        <Text class="text-[13px] leading-[18px] text-foreground">
          {`Installed (${version}). Sign in so agents can use your account.`}
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">{props.plan}</Text>
      </View>
      <View class="gap-1.5">
        <Button
          label="Sign in"
          variant="primary"
          testID={`${props.testID}-sign-in`}
          onPress={props.onSignIn}
          disabled={props.busy}
          busy={props.busy}
          class="self-stretch"
        />
        <Button
          label="Use an API key instead"
          variant="ghost"
          size="sm"
          testID={`${props.testID}-api-key`}
          onPress={props.onApiKey}
          disabled={props.busy}
          class="self-center"
        />
      </View>
    </View>
  );
}

export type SigningInBodyProps = {
  readonly busy: boolean;
  readonly onReopen?: () => void;
  readonly onCancel?: () => void;
  readonly testID: string;
};

/** `signing_in` card body: browser illustration, Reopen / Cancel. */
export function SigningInBody(props: SigningInBodyProps) {
  return (
    <View class="flex-1 gap-3 justify-between">
      <View class="flex-row items-center gap-3">
        <View
          testID={`${props.testID}-browser`}
          class="w-[86px] h-[62px] rounded-[7px] border border-border bg-surface-2 overflow-hidden flex-none"
          accessibilityLabel="Browser window"
          role="image"
        >
          <View class="h-3 bg-surface-3 flex-row items-center gap-[3px] px-[5px]">
            <View class="w-1 h-1 rounded-full bg-border" />
            <View class="w-1 h-1 rounded-full bg-border" />
            <View class="w-1 h-1 rounded-full bg-border" />
          </View>
          <View class="flex-1 items-center justify-center">
            <Icon name="key" size={16} color="primary" decorative />
          </View>
        </View>
        <View class="flex-1 gap-0.5 min-w-0">
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            Finish signing in in your browser
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            This card updates by itself when you're done.
          </Text>
        </View>
      </View>
      <View class="flex-row gap-2">
        <Button
          label="Reopen browser"
          icon="external"
          testID={`${props.testID}-reopen`}
          onPress={props.onReopen}
          disabled={props.busy}
          class="flex-1"
        />
        <Button
          label="Cancel"
          variant="ghost"
          testID={`${props.testID}-cancel-sign-in`}
          onPress={props.onCancel}
          disabled={props.busy}
        />
      </View>
    </View>
  );
}
