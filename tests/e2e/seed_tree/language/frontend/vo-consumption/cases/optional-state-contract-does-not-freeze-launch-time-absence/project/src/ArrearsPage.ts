/** @N entryState */
const arrears: { payable?: number } = {};

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  return arrears.payable ?? 0;
}
