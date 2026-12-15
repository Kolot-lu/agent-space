import { View } from "nsh";
import type { DaemonClient, ProjectIconCache } from "../../../api";
import type { Project } from "../../../generated";
import { Panel } from "../../../ui";
import { SettingsPage } from "../settings-page";
import { CoordinatorEditSwitch } from "./coordinator-edit-switch";
import { createIdentityEditor } from "./identity-editor-controller";
import { IdentityIconEditor } from "./identity-icon-editor";
import { IdentityTextFields } from "./identity-text-fields";
import {
  defaultPickProjectIcon,
  type PickProjectIconFn,
} from "./pick-project-icon";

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
};

/**
 * Project settings → General: icon, name, description, coordinator edit switch.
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

  return (
    <SettingsPage
      testID="project-general-root"
      title="General"
      titleTestID="project-general-title"
      subtitle={`How ${editor.project().name} appears in the sidebar, the project switcher and the Projects list. Changes save automatically.`}
    >
      <Panel testID="project-general-identity" class="p-4 gap-4">
        <IdentityIconEditor
          icon={editor.project().icon}
          name={editor.project().name}
          imageData={editor.imageData()}
          mode={editor.mode()}
          emojiDraft={editor.emojiDraft()}
          color={editor.colorDraft()}
          error={editor.iconError()}
          coordinatorAtMs={mark()?.icon === true ? mark()!.atMs : null}
          onModeChange={editor.onModeChange}
          onEmojiChange={(value) => {
            editor.emojiDraft.set(value);
            editor.iconError.set(null);
          }}
          onEmojiCommit={() => {
            void editor.saveEmojiIcon();
          }}
          onColorChange={(color) => {
            editor.colorDraft.set(color);
            void editor.saveEmojiIcon();
          }}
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
          onNameChange={(value) => {
            editor.nameDraft.set(value);
            editor.nameError.set(null);
          }}
          onNameCommit={() => {
            void editor.saveName();
          }}
          onDescChange={(value) => {
            editor.descDraft.set(value.slice(0, editor.DESC_MAX));
            editor.descError.set(null);
          }}
          onDescCommit={() => {
            void editor.saveDescription();
          }}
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
    </SettingsPage>
  );
}
