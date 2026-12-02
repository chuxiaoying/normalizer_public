/** @N entryState */
const arrears = { summary: { caption: "" } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  if (arrears.summary.caption === "🦊") return arrears.summary.caption.length;
  return arrears.summary.caption.length === 0 ? 0 : 1;
}
