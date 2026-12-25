import { Text, View } from "nsh";
import { AppIconTile, Button, PRODUCT_NAME } from "../../ui";

/** First run hero: app icon, welcome title and one line on what the app does. */
export function WelcomeHeading() {
  return (
    <View class="flex-row items-center gap-3.5">
      <AppIconTile testID="providers-app-icon" />
      <View class="flex-1 gap-1 min-w-0">
        <Text
          testID="providers-welcome"
          class="text-[20px] leading-[26px] font-semibold text-foreground"
        >
          {`Welcome to ${PRODUCT_NAME}`}
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          {`${PRODUCT_NAME} runs AI coding agents for you. Connect one AI provider to start; it can use the subscription you already have.`}
        </Text>
      </View>
    </View>
  );
}

/** Providers page header (design `Providers`): title, line, Failover settings and Diagnostics. */
export function ProvidersPageHeading(props: {
  readonly onFailover?: () => void;
  readonly onDiagnostics: () => void;
}) {
  return (
    <View class="flex-row flex-wrap items-start gap-2.5">
      <View class="flex-1 min-w-[300px] gap-0.5">
        <Text
          testID="providers-page-title"
          class="text-[20px] leading-[26px] font-semibold text-foreground"
        >
          Providers
        </Text>
        <Text class="text-[12px] leading-[17px] text-muted-foreground">
          The AI services your agents run on, and the tools they need. Install, sign in and update
          from here; no terminal needed.
        </Text>
      </View>
      <If when={props.onFailover != null}>
        <Button
          icon="refresh"
          label="Failover settings"
          testID="providers-failover"
          onPress={props.onFailover}
        />
      </If>
      <Button
        icon="doctor"
        label="Diagnostics"
        variant="ghost"
        testID="providers-diagnostics"
        onPress={props.onDiagnostics}
      />
    </View>
  );
}
