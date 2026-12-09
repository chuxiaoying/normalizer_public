/**
 * @N entryState
 * @N entryState
 */
const spare = { value: 5 };
/** @N entryState */
const arrears = { status: { ready: false }, summary: { payable: 0 } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): number {
  return spare.value;
}
