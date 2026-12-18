import { Scroll, Text, View, signal } from "nsh";
import {
  GalleryButtonSection,
  GalleryInputEmptySection,
  GalleryListTabsSection,
  GalleryMarkIconsSection,
} from "./gallery-controls";
import {
  GalleryProviderCardsSection,
  GalleryProvidersSection,
} from "./gallery-providers";

/**
 * Primitive gallery for visual review. No daemon calls.
 */
export function GalleryScreen() {
  const tab = signal("spec");
  const draft = signal("shop-api");
  const selected = signal("backend");
  const provider = signal("claude");
  const selectOpen = signal(true);
  return (
    <View testID="gallery-root" class="flex-1 bg-background">
      <View class="px-4 pt-4 pb-2 border-b border-border gap-1">
        <Text testID="gallery-title" class="text-[20px] leading-[26px] font-semibold text-foreground">
          UI gallery
        </Text>
        <Text class="text-[13px] text-muted-foreground">
          Shared primitives from design tokens
        </Text>
      </View>
      <Scroll class="flex-1" contentClass="p-4 gap-6">
        <GalleryButtonSection />
        <GalleryProvidersSection provider={provider} selectOpen={selectOpen} />
        <GalleryMarkIconsSection />
        <GalleryProviderCardsSection />
        <GalleryListTabsSection selected={selected} tab={tab} />
        <GalleryInputEmptySection draft={draft} />
      </Scroll>
    </View>
  );
}
