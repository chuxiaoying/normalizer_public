/** @N entryState */
const arrears = { summary: { caption: "" } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  const caption = arrears.summary.caption;
  if (caption === "🦊") return caption.length;
  return caption.length === 0 ? 0 : 1;
}
