/** @N entryState */
const arrears = { status: { ready: false }, summary: { payable: 0 } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number | string {
  return arrears.status.ready ? 3 : "未知";
}
