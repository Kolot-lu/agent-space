import { Text, View, signal } from "nsh";
import { Button, TextInput } from "../../ui";
import { FieldError } from "../settings/field-error";
import type { GitSetupStore } from "./git-store";

export type GitIdentityFormProps = {
  readonly store: GitSetupStore;
  readonly testID: string;
};

/**
 * "Your name" and "Email for commits" with Save. Validation runs before anything is sent, and
 * the fields keep what was typed when saving fails.
 */
export function GitIdentityForm(props: GitIdentityFormProps) {
  const store = props.store;
  const name = signal(store.setup()?.name ?? "");
  const email = signal(store.setup()?.email ?? "");
  const editing = () => store.editing();
  return (
    <View class="gap-2">
      <View class="flex-row gap-2">
        <View class="flex-1 min-w-0 gap-1">
          <Text class="text-[12px] font-medium text-fg-2">Your name</Text>
          <TextInput
            testID={`${props.testID}-name`}
            value={name()}
            onChange={(value) => name.set(value)}
            onSubmit={() => void store.save(name(), email())}
            placeholder="Ana Lopez"
            autoCapitalize="words"
            accessibilityLabel="Your name"
          />
          <FieldError testID={`${props.testID}-name-error`} message={store.fieldErrors().name} />
        </View>
        <View class="flex-1 min-w-0 gap-1">
          <Text class="text-[12px] font-medium text-fg-2">Email for commits</Text>
          <TextInput
            testID={`${props.testID}-email`}
            value={email()}
            onChange={(value) => email.set(value)}
            onSubmit={() => void store.save(name(), email())}
            placeholder="ana@example.com"
            autoCapitalize="none"
            accessibilityLabel="Email for commits"
          />
          <FieldError testID={`${props.testID}-email-error`} message={store.fieldErrors().email} />
        </View>
      </View>
      <Text class="text-[12px] leading-[16px] text-fg-3">
        Use the email of your GitHub or GitLab account so commits link to you. Saved in your
        global git settings.
      </Text>
      <FieldError testID={`${props.testID}-error`} message={store.error()} />
      <View class="flex-row justify-end gap-2">
        <If when={editing()}>
          <Button
            label="Cancel"
            testID={`${props.testID}-cancel`}
            onPress={store.cancelEdit}
            disabled={store.saving()}
          />
        </If>
        <Button
          label="Save"
          variant="primary"
          testID={`${props.testID}-save`}
          onPress={() => void store.save(name(), email())}
          busy={store.saving()}
          disabled={store.saving()}
        />
      </View>
    </View>
  );
}
