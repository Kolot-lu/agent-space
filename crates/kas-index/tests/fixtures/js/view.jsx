/** Label chip rendered as JSX. */
export function Chip(props) {
  return <span className="chip">{props.text}</span>;
}

/** Plain helper used by the chip. */
export function chipClass() {
  return "chip";
}
