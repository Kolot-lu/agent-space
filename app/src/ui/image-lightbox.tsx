import { Image, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button } from "./button";

export type ImageLightboxProps = {
  readonly open: boolean;
  readonly src: string | null;
  readonly caption: string;
  readonly testID?: string;
  readonly onClose: () => void;
};

/**
 * Full-size image viewer: dark scrim, fitted image, caption, Close, Escape.
 */
export function ImageLightbox(props: ImageLightboxProps) {
  const testID = () => props.testID ?? "image-lightbox";
  return (
    <Dialog
      open={props.open}
      animation="fade"
      accessibilityLabel="Image preview"
      closeOnEscape
      closeOnBackdropPress
      onOpenChange={(event) => {
        if (!event.open) {
          props.onClose();
        }
      }}
      backdropClass="bg-lightbox-scrim"
      class="m-auto max-w-[92%] max-h-[92%] bg-transparent"
    >
      <View testID={testID()} class="flex-col items-center gap-2.5 px-4 py-6">
        <If when={props.src != null && props.src !== ""}>
          <Image
            testID={`${testID()}-image`}
            src={props.src!}
            class="max-w-[720px] max-h-[70%] rounded-(--radius-dialog)"
            style={{ width: 720, height: 480, objectFit: "contain" }}
          />
        </If>
        <View class="flex-row items-center gap-2.5">
          <Text
            testID={`${testID()}-caption`}
            class="text-[12px] leading-[16px] text-lightbox-fg"
          >
            {props.caption}
          </Text>
          <Button
            label="Close"
            size="sm"
            testID={`${testID()}-close`}
            onPress={props.onClose}
          />
        </View>
      </View>
    </Dialog>
  );
}
