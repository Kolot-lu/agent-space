import { Text, View, type JSX } from "nsh";

export function GallerySection(props: { title: string; children?: JSX.Element }) {
  return (
    <View class="gap-2">
      <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}
