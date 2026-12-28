import { Chip } from "../../ui";

/** Marks a run that shares the device with a heavy command. */
export function BesideChip(props: { readonly testID?: string }) {
  return (
    <Chip
      label="beside"
      tooltip="Ran beside a heavy command"
      accessibilityLabel="Ran beside a heavy command"
      testID={props.testID}
      class="flex-none"
    />
  );
}
