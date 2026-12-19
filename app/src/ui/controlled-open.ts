import { signal } from "nsh";

/** Controlled or uncontrolled open flag shared by popover pickers. */
export type ControlledOpenProps = {
  readonly open?: boolean;
  readonly onOpenChange?: (open: boolean) => void;
};

/**
 * Local open state that yields to a controlled `open` prop and notifies
 * `onOpenChange`.
 */
export function createControlledOpen(props: ControlledOpenProps): {
  readonly isOpen: () => boolean;
  readonly setOpen: (next: boolean) => void;
} {
  const localOpen = signal(false);
  const isOpen = (): boolean => props.open ?? localOpen();
  const setOpen = (next: boolean): void => {
    if (props.open === undefined) {
      localOpen.set(next);
    }
    props.onOpenChange?.(next);
  };
  return { isOpen, setOpen };
}
