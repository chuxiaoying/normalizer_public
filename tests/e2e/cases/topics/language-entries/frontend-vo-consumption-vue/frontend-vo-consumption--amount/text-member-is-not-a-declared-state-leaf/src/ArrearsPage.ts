/** @N entryState */
const arrears = { summary: { caption: "" } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  return arrears.summary.caption.length ? (arrears.summary.caption === "🦊" ? arrears.summary.caption.length : 1) : 0;
}
