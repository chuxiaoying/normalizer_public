/** @N entryState */
const arrears = { summary: { caption: "" } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  const caption = arrears.summary.caption;
  return caption.length ? (caption === "🦊" ? caption.length : 1) : 0;
}
