import { Text, View } from "nsh";
import type { OnboardingFindingsDto } from "../../generated";
import { Chip, Icon, Panel, StatusPill } from "../../ui";
import { envFileViews, iconFileViews } from "./onboarding-files-map";

export type OnboardingFilesProps = {
  readonly findings: OnboardingFindingsDto | null;
};

/**
 * `.env` files (offered or why not, key names only) and icon candidates from the findings.
 */
export function OnboardingFiles(props: OnboardingFilesProps) {
  const envs = () => envFileViews(props.findings);
  const icons = () => iconFileViews(props.findings);
  return (
    <If when={envs().length > 0 || icons().length > 0}>
      <Panel testID="onboarding-files" class="overflow-hidden">
        <Each of={[...envs()]} key={(file) => file.id}>
          {(file) => (
            <View
              testID={`onboarding-env-${file().path}`}
              class="flex-row flex-wrap items-center gap-2 px-3.5 py-2 border-b border-border"
            >
              <Icon name="key" size={12} color="muted-foreground" decorative />
              <Text class="text-[13px] font-mono text-foreground">{file().path}</Text>
              <Chip label={file().env} />
              <StatusPill
                kind={file().offered ? "waiting" : "idle"}
                label={file().status}
                testID={`onboarding-env-${file().path}-status`}
              />
              <View class="flex-1 min-w-[120px] flex-row flex-wrap gap-1">
                <Each of={[...file().keys]} key={(name) => name}>
                  {(name) => <Chip label={name()} mono />}
                </Each>
              </View>
            </View>
          )}
        </Each>
        <Each of={[...icons()]} key={(icon) => icon.id}>
          {(icon) => (
            <View
              testID={`onboarding-icon-${icon().path}`}
              class="flex-row flex-wrap items-center gap-2 px-3.5 py-2 border-b border-border"
            >
              <Icon name="file" size={12} color="muted-foreground" decorative />
              <Text class="text-[13px] font-mono text-foreground">{icon().path}</Text>
              <Chip label={icon().format} />
              <StatusPill
                kind={icon().usable ? "done" : "idle"}
                label={icon().status}
                testID={`onboarding-icon-${icon().path}-status`}
              />
            </View>
          )}
        </Each>
      </Panel>
    </If>
  );
}
