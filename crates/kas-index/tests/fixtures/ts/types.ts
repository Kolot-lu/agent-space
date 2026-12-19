/** Shape of a catalog row. */
export interface Item {
  name: string;
}

/** Allowed catalog states. */
export enum Status {
  Ready = "ready",
  Busy = "busy",
}

/** Identifier alias. */
export type ItemId = string;
