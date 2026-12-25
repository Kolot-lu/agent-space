import { Text, View } from "nsh";
import { OrbitMark, PRODUCT_NAME } from "../ui";

/**
 * Startup screen: the orbit mark circles once every ~1.8 s under the product name.
 * `phase` freezes the dot (screenshots).
 */
export function AppStarting(props: { readonly phase?: number }) {
  return (
    <View
      testID="app-starting"
      accessibilityLabel="Starting"
      class="flex-1 items-center justify-center gap-3 bg-background"
    >
      <OrbitMark size={64} phase={props.phase} testID="app-starting-logo" />
      <Text class="text-[13px] text-muted-foreground">{PRODUCT_NAME}</Text>
    </View>
  );
}
