import { Text, View } from "nsh";
import type { IconColor, ProjectIcon } from "../../../generated";
import {
  ProjectIcon as ProjectIconView,
  SegmentedControl,
  TextInput,
} from "../../../ui";
import { FieldError } from "../field-error";
import { CoordinatorChangedMarker } from "./coordinator-changed-marker";
import { IconColorSwatches } from "./icon-color-swatches";

export type IconEditorMode = "upload" | "emoji" | "monogram";

export type IdentityIconEditorProps = {
  readonly icon: ProjectIcon;
  readonly name: string;
  readonly imageData: string | null;
  readonly mode: IconEditorMode;
  readonly emojiDraft: string;
  readonly color: IconColor;
  readonly error: string | null;
  readonly coordinatorAtMs: number | null;
  readonly onModeChange: (mode: IconEditorMode) => void;
  readonly onEmojiChange: (emoji: string) => void;
  readonly onEmojiCommit: () => void;
  readonly onColorChange: (color: IconColor) => void;
  readonly onUndoCoordinator: () => void;
};

/** Matches Settings.dc.html → General: Upload image… · Emoji and color · Monogram. */
const MODE_OPTIONS = [
  { value: "upload" as const, label: "Upload image…" },
  { value: "emoji" as const, label: "Emoji and color" },
  { value: "monogram" as const, label: "Monogram" },
];

/**
 * Icon preview, type segmented control, emoji/color editors and upload errors.
 * Selecting "Upload image…" opens the file dialog (no separate button).
 */
export function IdentityIconEditor(props: IdentityIconEditorProps) {
  return (
    <View testID="project-general-icon" class="flex-row gap-4 items-start flex-wrap">
      <View class="items-center gap-1.5">
        <ProjectIconView
          icon={props.icon}
          name={props.name}
          size={64}
          imageData={props.imageData}
          testID="project-general-icon-preview"
        />
        <If when={props.imageData != null && props.imageData !== ""}>
          <Text testID="project-general-icon-image-loaded" class="text-[1px] text-transparent">
            img
          </Text>
        </If>
        <Text class="text-[12px] leading-[16px] text-fg-3">Icon</Text>
      </View>
      <View class="flex-1 min-w-[280px] gap-2.5">
        <SegmentedControl
          testID="project-general-icon-mode"
          accessibilityLabel="Icon type"
          options={MODE_OPTIONS}
          value={props.mode}
          onChange={props.onModeChange}
        />
        <If when={props.mode === "emoji"}>
          <View class="gap-2">
            <TextInput
              testID="project-general-emoji"
              accessibilityLabel="Emoji"
              value={props.emojiDraft}
              placeholder="📁"
              autoCorrect={false}
              autoCapitalize="none"
              class="max-w-[120px]"
              onChange={props.onEmojiChange}
              onBlur={props.onEmojiCommit}
              onSubmit={() => props.onEmojiCommit()}
            />
            <IconColorSwatches
              value={props.color}
              onChange={props.onColorChange}
            />
          </View>
        </If>
        <Text class="text-[12px] leading-[16px] text-fg-3">
          Square images work best (PNG or JPG, at least 128 px). Without an icon
          you get a monogram tile.
        </Text>
        <FieldError testID="project-general-icon-error" message={props.error} />
        <If when={props.coordinatorAtMs != null}>
          <CoordinatorChangedMarker
            testID="project-general-icon-coordinator"
            atMs={props.coordinatorAtMs!}
            onUndo={props.onUndoCoordinator}
          />
        </If>
      </View>
    </View>
  );
}
