/** @N entryState */
const arrears: { payable?: number } = { payable: 3 };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  return arrears.payable ?? 0;
}
