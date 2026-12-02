/** @N componentProp PayableCard#balance.notice */
const property = 4;

/** @N entryState */
const arrears = { status: { ready: false }, summary: { payable: 0 } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  return arrears.summary.payable;
}
