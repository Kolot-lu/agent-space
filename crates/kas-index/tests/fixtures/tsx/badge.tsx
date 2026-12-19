/** Lowercase helper, not a component. */
export function badgeText(count: number): string {
  return `${count}`;
}

/** Numeric badge label. */
export function Badge(props: { count: number }) {
  return <span>{badgeText(props.count)}</span>;
}
