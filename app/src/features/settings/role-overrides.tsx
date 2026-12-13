import { Text, View, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import { setRoleModel } from "../../api/settings";
import type {
  ModelChoice,
  ModelSettings,
  Project,
  ProviderInfo,
  RoleModel,
} from "../../generated";
import { Button, Panel, TextInput } from "../../ui";
import { coordinatorProviders, type ModelCatalog } from "./model-catalog";
import { ModelPicker } from "./model-picker";
import { RoleRow } from "./role-row";

export type RoleOverridesProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly roles: readonly RoleModel[];
  readonly providers: readonly ProviderInfo[];
  readonly catalog: ModelCatalog;
  readonly fallback: ModelChoice;
  readonly isReady?: (provider: string) => boolean;
  readonly onSetup?: (provider: string) => void;
  readonly onApplied: (settings: ModelSettings) => void;
};

/**
 * Role overrides: summary rows, inline edit, and add.
 */
export function RoleOverrides(props: RoleOverridesProps) {
  const editingRole = signal<string | null>(null);
  const editDraft = signal<ModelChoice | null>(null);
  const adding = signal(false);
  const addName = signal("");
  const addDraft = signal<ModelChoice | null>(null);
  const roleError = signal<string | null>(null);
  const busy = signal(false);

  function beginAdd(): void {
    editingRole.set(null);
    editDraft.set(null);
    addName.set("");
    addDraft.set(props.fallback);
    adding.set(true);
    roleError.set(null);
    void props.catalog.loadModels(props.fallback.provider);
  }

  function beginEdit(role: RoleModel): void {
    adding.set(false);
    editingRole.set(role.role);
    editDraft.set(role.model);
    roleError.set(null);
    void props.catalog.loadModels(role.model.provider);
  }

  async function saveAdd(): Promise<void> {
    const name = addName().trim();
    const model = addDraft();
    if (name.length === 0) {
      roleError.set("Enter a role name");
      return;
    }
    if (model == null) {
      return;
    }
    await commit(name, model, () => {
      adding.set(false);
      addName.set("");
      addDraft.set(null);
    });
  }

  async function saveEdit(): Promise<void> {
    const role = editingRole();
    const model = editDraft();
    if (role == null || model == null) {
      return;
    }
    await commit(role, model, () => {
      editingRole.set(null);
      editDraft.set(null);
    });
  }

  async function removeRole(role: string): Promise<void> {
    await commit(role, null, () => {
      if (editingRole() === role) {
        editingRole.set(null);
        editDraft.set(null);
      }
    });
  }

  async function commit(
    role: string,
    model: ModelChoice | null,
    after: () => void,
  ): Promise<void> {
    busy.set(true);
    roleError.set(null);
    try {
      const next = await setRoleModel(props.client, props.project.id, role, model);
      props.onApplied(next);
      after();
    } catch (caught) {
      roleError.set(errorMessage(caught));
    } finally {
      busy.set(false);
    }
  }

  return (
    <View class="gap-3">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[15px] leading-[20px] font-semibold text-foreground">
          Roles
        </Text>
        <Button
          label="Add role"
          size="sm"
          testID="role-add"
          disabled={busy()}
          onPress={beginAdd}
        />
      </View>
      <If when={adding() && addDraft() != null}>
        <Panel class="p-4 gap-3" testID="role-add-form">
          <TextInput
            value={addName()}
            onChange={(value) => addName.set(value)}
            placeholder="Role name"
            accessibilityLabel="Role name"
            testID="role-add-name"
          />
          <ModelPicker
            value={addDraft()!}
            providers={props.providers}
            models={props.catalog.modelsFor(addDraft()!.provider)}
            onChange={(value) => addDraft.set(value)}
            onProviderChange={(provider) => {
              void props.catalog.loadModels(provider);
            }}
            isReady={props.isReady}
            onSetup={props.onSetup}
            disabled={busy()}
            testID="role-add-model"
          />
          <If when={roleError() != null && roleError() !== ""}>
            <Text testID="role-add-error" class="text-[12px] leading-[16px] text-destructive">
              {roleError()}
            </Text>
          </If>
          <View class="flex-row gap-2">
            <Button
              label="Save"
              size="sm"
              variant="primary"
              testID="role-add-save"
              busy={busy()}
              onPress={() => {
                void saveAdd();
              }}
            />
            <Button
              label="Cancel"
              size="sm"
              variant="ghost"
              testID="role-add-cancel"
              onPress={() => adding.set(false)}
            />
          </View>
        </Panel>
      </If>
      <Panel class="overflow-hidden" testID="role-overrides">
        <If when={props.roles.length === 0}>
          <Text
            testID="role-overrides-empty"
            class="px-3 py-3 text-[13px] text-muted-foreground"
          >
            No role overrides
          </Text>
        </If>
        <Each of={props.roles} key={(item) => item.role}>
          {(role) => (
            <RoleRow
              role={role()}
              editing={editingRole() === role().role}
              draft={editDraft()}
              providers={providersFor(props.providers, role().role)}
              models={props.catalog.modelsFor(
                (editingRole() === role().role ? editDraft() : role().model)?.provider ??
                  role().model.provider,
              )}
              error={editingRole() === role().role ? roleError() : null}
              busy={busy()}
              onEdit={() => beginEdit(role())}
              onChange={(value) => editDraft.set(value)}
              onProviderChange={(provider) => {
                void props.catalog.loadModels(provider);
              }}
              isReady={props.isReady}
              onSetup={props.onSetup}
              onSave={() => {
                void saveEdit();
              }}
              onRemove={() => {
                void removeRole(role().role);
              }}
            />
          )}
        </Each>
      </Panel>
    </View>
  );
}

function providersFor(
  providers: readonly ProviderInfo[],
  role: string,
): readonly ProviderInfo[] {
  if (role === "coordinator") {
    return coordinatorProviders(providers);
  }
  return providers;
}
