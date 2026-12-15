import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { ProjectIcon } from "../src/ui";
import { SAMPLE_ICON_PNG_DATA_URL } from "../src/features/projects";

/** Headless ProjectIcon variants for unit tests. */
function Harness() {
  return (
    <View testID="project-icon-harness" class="gap-3 p-4 bg-background">
      <View class="flex-row items-center gap-2">
        <ProjectIcon
          testID="icon-monogram"
          icon={{ kind: "monogram" }}
          name="agent-space"
          size={28}
        />
        <Text testID="icon-monogram-label">A</Text>
      </View>
      <View class="flex-row items-center gap-2">
        <ProjectIcon
          testID="icon-emoji"
          icon={{ kind: "emoji", emoji: "🛒", color: "green" }}
          name="shop-api"
          size={28}
        />
        <Text testID="icon-emoji-label">🛒</Text>
      </View>
      <View class="flex-row items-center gap-2">
        <ProjectIcon
          testID="icon-image-fallback"
          icon={{ kind: "image", url: "kas-data://projects/x/icon.png" }}
          name="landing"
          size={28}
        />
        <Text testID="icon-image-fallback-label">L</Text>
      </View>
      <View class="flex-row items-center gap-2">
        <ProjectIcon
          testID="icon-image"
          icon={{ kind: "image", url: "kas-data://projects/x/icon.png" }}
          name="landing"
          size={28}
          imageData={SAMPLE_ICON_PNG_DATA_URL}
        />
        <Text testID="icon-image-label">img</Text>
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
