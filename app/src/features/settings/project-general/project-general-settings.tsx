import { Text, View } from "nsh";
import type { DaemonClient, ProjectIconCache } from "../../../api";
import type { Project } from "../../../generated";
import { Panel } from "../../../ui";
import { SettingsPage } from "../settings-page";
import { CoordinatorEditSwitch } from "./coordinator-edit-switch";
import { createIdentityEditor } from "./identity-editor-controller";
import { IdentityIconEditor } from "./identity-icon-editor";
import { IdentityTextFields } from "./identity-text-fields";
import { OnboardSection } from "./onboard-section";
import {
  defaultPickProjectIcon,
  type PickProjectIconFn,
} from "./pick-project-icon";
import { createRemoveProjectController } from "./remove-project-controller";
import { RemoveProjectSection } from "./remove-project-section";

export type { PickProjectIconFn };

export type ProjectGeneralSettingsProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly iconCache?: ProjectIconCache;
  /**
   * Pre-resolved icon data URL (tests / screenshots), same idea as
   * Projects' `imageDataById`.
   */
  readonly imageData?: string | null;
  readonly pickImage?: PickProjectIconFn;
  /** After a successful remove: leave the project (Projects screen). */
  readonly onRemoved?: () => void;
};

/**
 * Project settings → General: icon, name, description, coordinator edit switch,
 * and remove project.
 */
export function ProjectGeneralSettings(props: ProjectGeneralSettingsProps) {
  const pickImage = props.pickImage ?? defaultPickProjectIcon;
  const editor = createIdentityEditor({
    client: props.client,
    initial: props.project,
    getIconCache: () => props.iconCache,
    initialImageData: props.imageData,
    pickImage,
    getPropsProject: () => props.project,
  });
  const mark = () => editor.marks();
  const remove = createRemoveProjectController({
    client: props.client,
    getProject: () => props.project,
    onRemoved: () => props.onRemoved?.(),
  });

  return (
    <SettingsPage
      testID="project-general-root"
      title="General"
      titleTestID="project-general-title"
      subtitle={`How ${editor.project().name} appears in the sidebar, the project switcher and the Projects list. Changes save automatically.`}
    >
      <View
        testID="project-general-save-status"
        class="min-h-[18px] items-end justify-center -mt-2"
        accessibilityLiveRegion="polite"
      >
        <If when={editor.saveStatus().kind === "saving"}>
          <Text
            testID="project-general-save-saving"
            class="text-[12px] leading-[16px] text-muted-foreground"
          >
            Saving…
          </Text>
        </If>
        <If when={editor.saveStatus().kind === "saved"}>
          <Text
            testID="project-general-save-saved"
            class="text-[12px] leading-[16px] text-muted-foreground"
          >
            Saved
          </Text>
        </If>
        <If when={editor.saveStatus().kind === "error"}>
          <Text
            testID="project-general-save-error"
            class="text-[12px] leading-[16px] text-destructive text-right max-w-[360px]"
          >
            {editor.saveStatus().message ?? "Could not save"}
          </Text>
        </If>
      </View>
      <Panel testID="project-general-identity" class="p-4 gap-4">
        <IdentityIconEditor
          icon={editor.previewIcon()}
          name={editor.project().name}
          imageData={editor.imageData()}
          mode={editor.mode()}
          emojiDraft={editor.emojiDraft()}
          color={editor.colorDraft()}
          error={editor.iconError()}
          coordinatorAtMs={mark()?.icon === true ? mark()!.atMs : null}
          onModeChange={editor.onModeChange}
          onEmojiChange={editor.onEmojiChange}
          onEmojiCommit={editor.onEmojiCommit}
          onColorChange={editor.onColorChange}
          onUndoCoordinator={() => {
            void editor.undoCoordinator();
          }}
        />
        <View class="h-[0.5px] bg-border" />
        <IdentityTextFields
          name={editor.nameDraft()}
          root={editor.project().root}
          description={editor.descDraft()}
          nameError={editor.nameError()}
          descError={editor.descError()}
          nameMarkedAt={mark()?.name === true ? mark()!.atMs : null}
          descMarkedAt={mark()?.description === true ? mark()!.atMs : null}
          restored={editor.restored()}
          descMax={editor.DESC_MAX}
          onNameChange={editor.onNameChange}
          onNameCommit={editor.onNameCommit}
          onDescChange={editor.onDescChange}
          onDescCommit={editor.onDescCommit}
          onUndoCoordinator={() => {
            void editor.undoCoordinator();
          }}
        />
      </Panel>
      <CoordinatorEditSwitch
        enabled={editor.project().coordinator_can_edit_identity}
        error={editor.switchError()}
        onChange={(enabled) => {
          void editor.onCoordinatorSwitch(enabled);
        }}
      />
      <OnboardSection client={props.client} project={props.project.id} />
      <RemoveProjectSection
        name={editor.project().name}
        root={editor.project().root}
        controller={remove}
      />
    </SettingsPage>
  );
}
