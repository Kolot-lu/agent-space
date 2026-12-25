import { Text, View, signal } from "nsh";
import type { Project, SecretDto, SecretScopeDto } from "../../generated";
import { AppDialog, Button, SelectField, TextInput } from "../../ui";
import type { SecretsController } from "./secrets-controller";

/** Add / edit / rotate / delete dialogs and the rotate restart offer. */
export function SecretsEditor(props: {
  readonly controller: SecretsController;
  readonly project: Project;
}) {
  const controller = props.controller;
  const current = () =>
    controller.secrets().find((row) => row.id === controller.editingId());
  const title = () => {
    if (controller.editor() === "edit") {
      return `Edit ${current()?.name ?? "secret"}`;
    }
    if (controller.editor() === "rotate") {
      return `Rotate ${current()?.name ?? "secret"}`;
    }
    if (controller.editor() === "delete") {
      return `Delete ${current()?.name ?? "secret"}?`;
    }
    return "Add secret";
  };
  return (
    <View>
      <AppDialog
        open={
          controller.editor() === "add" ||
          controller.editor() === "edit" ||
          controller.editor() === "rotate"
        }
        accessibilityLabel={title()}
        onOpenChange={(event) => {
          if (!event.open) {
            controller.closeEditor();
          }
        }}
        class="m-auto w-[440px] gap-3 rounded-(--radius-panel) bg-card p-5"
      >
        <If
          when={
            controller.editor() === "add" ||
            controller.editor() === "edit" ||
            controller.editor() === "rotate"
          }
        >
          <SecretForm
            controller={controller}
            project={props.project}
            title={title()}
            row={current()}
          />
        </If>
      </AppDialog>
      <AppDialog
        open={controller.editor() === "delete"}
        role="alertdialog"
        accessibilityLabel="Delete secret"
        onOpenChange={(event) => {
          if (!event.open) {
            controller.closeEditor();
          }
        }}
        class="m-auto w-[400px] gap-3 rounded-(--radius-panel) bg-card p-5"
      >
        <View testID="secrets-delete-dialog" class="gap-3">
          <Text class="text-[16px] font-semibold text-foreground">{title()}</Text>
          <Text class="text-[13px] text-muted-foreground">
            Commands that already received the value keep running. New commands
            will not get this name.
          </Text>
          <View class="flex-row justify-end gap-2">
            <Button
              label="Cancel"
              testID="secrets-delete-cancel"
              onPress={controller.closeEditor}
            />
            <Button
              label="Delete"
              variant="danger"
              testID="secrets-delete-confirm"
              onPress={() => {
                void controller.confirmDelete();
              }}
            />
          </View>
        </View>
      </AppDialog>
      <AppDialog
        open={controller.affected() != null}
        accessibilityLabel="Restart running commands"
        onOpenChange={(event) => {
          if (!event.open) {
            controller.dismissAffected();
          }
        }}
        class="m-auto w-[420px] gap-3 rounded-(--radius-panel) bg-card p-5"
      >
        <View testID="secrets-restart-dialog" class="gap-3">
          <Text class="text-[16px] font-semibold text-foreground">
            {`Restart ${controller.affected()?.runs.length ?? 0} running commands`}
          </Text>
          <Text class="text-[13px] text-muted-foreground">
            Those commands still have the previous value. Restart kills each
            one and runs it again with the new secret.
          </Text>
          <View class="flex-row justify-end gap-2">
            <Button
              label="Keep running"
              testID="secrets-restart-skip"
              onPress={controller.dismissAffected}
            />
            <Button
              label={`Restart ${controller.affected()?.runs.length ?? 0} running commands`}
              variant="primary"
              testID="secrets-restart-confirm"
              onPress={() => {
                void controller.restartAffected();
              }}
            />
          </View>
        </View>
      </AppDialog>
    </View>
  );
}

/** Form state starts from the edited row when the dialog opens (mounted per open). */
function SecretForm(props: {
  readonly controller: SecretsController;
  readonly project: Project;
  readonly title: string;
  readonly row: SecretDto | undefined;
}) {
  const controller = props.controller;
  const row = props.row;
  const adding = controller.editor() === "add" || row == null;
  const name = signal(adding ? "" : row.name);
  const description = signal(adding ? "" : row.description);
  const value = signal("");
  const env = signal(adding ? "dev" : row.env);
  const scope = signal(
    adding || row.scope.kind !== "repo" ? "project" : row.scope.repo,
  );
  const title = () => props.title;
  return (
        <View testID="secrets-editor" class="gap-3">
          <Text class="text-[16px] font-semibold text-foreground">{title()}</Text>
          <If when={controller.editor() === "add"}>
            <TextInput
              value={name()}
              placeholder="DATABASE_URL"
              accessibilityLabel="Secret name"
              testID="secrets-editor-name"
              onChange={name.set}
            />
            <SelectField
              label="Scope"
              value={scope()}
              options={scopeOptions(props.project)}
              onChange={scope.set}
              testID="secrets-editor-scope"
            />
            <SelectField
              label="Environment"
              value={env()}
              options={[
                { value: "dev", label: "dev" },
                { value: "test", label: "test" },
              ]}
              onChange={env.set}
              testID="secrets-editor-env"
            />
          </If>
          <If when={controller.editor() !== "rotate"}>
            <TextInput
              value={description()}
              placeholder="What agents should know"
              accessibilityLabel="Description"
              testID="secrets-editor-description"
              onChange={description.set}
            />
          </If>
          <TextInput
            value={value()}
            masked
            placeholder="Value"
            accessibilityLabel="Secret value"
            testID="secrets-editor-value"
            onChange={value.set}
          />
          <View class="flex-row justify-end gap-2">
            <Button
              label="Cancel"
              testID="secrets-editor-cancel"
              onPress={controller.closeEditor}
            />
            <Button
              label="Save"
              variant="primary"
              testID="secrets-editor-save"
              onPress={() => {
                if (controller.editor() === "rotate") {
                  const id = controller.editingId();
                  if (id != null) {
                    void controller.rotate(id, value());
                  }
                  return;
                }
                void controller.saveSecret({
                  name: name(),
                  description: description(),
                  scope: parseScope(scope(), props.project),
                  env: env(),
                  value: value(),
                });
              }}
            />
          </View>
        </View>
  );
}

function scopeOptions(
  project: Project,
): { value: string; label: string }[] {
  return [
    { value: "project", label: "Project" },
    ...project.repos.map((repo) => ({
      value: repo.id,
      label: `Repo ${repo.name}`,
    })),
  ];
}

function parseScope(value: string, project: Project): SecretScopeDto {
  if (value === "project") {
    return { kind: "project" };
  }
  const repo = project.repos.find((item) => item.id === value);
  const fallback = project.repos[0];
  if (repo == null && fallback == null) {
    return { kind: "project" };
  }
  return { kind: "repo", repo: repo?.id ?? fallback?.id ?? value };
}

export function secretById(
  secrets: readonly SecretDto[],
  id: string | null,
): SecretDto | undefined {
  return secrets.find((row) => row.id === id);
}
