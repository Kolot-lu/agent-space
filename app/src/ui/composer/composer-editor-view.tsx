import { RichEditor, type RichEditorSession } from "nsh/base";
import { COMPOSER_EDITOR_CLASSES, COMPOSER_EDITOR_STYLES } from "./classes";

export type ComposerEditorViewProps = {
  readonly testID: string;
  readonly editor: RichEditorSession;
  readonly placeholder: string;
  readonly accessibilityLabel?: string;
  readonly editable: boolean;
  readonly maxHeight: number;
  readonly onFocus: () => void;
  readonly onBlur: () => void;
};

/** The growing Markdown field of the composer. */
export function ComposerEditorView(props: ComposerEditorViewProps) {
  return (
    <RichEditor
      testID={props.testID}
      editor={props.editor}
      placeholder={props.placeholder}
      accessibilityLabel={props.accessibilityLabel}
      editable={props.editable}
      autoCorrect={false}
      classes={COMPOSER_EDITOR_CLASSES}
      styles={COMPOSER_EDITOR_STYLES}
      onFocus={props.onFocus}
      onBlur={props.onBlur}
      style={{ minHeight: 40, maxHeight: props.maxHeight }}
      class="min-w-0 w-full"
    />
  );
}
