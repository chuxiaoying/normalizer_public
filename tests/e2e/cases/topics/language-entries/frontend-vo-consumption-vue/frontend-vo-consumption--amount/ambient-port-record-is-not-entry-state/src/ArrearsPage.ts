/** @N external */
declare const ambient: { amount: number };

/** @N entryState */
const arrears = { status: { ready: false }, summary: { payable: 0 } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  return ambient.amount;
}
