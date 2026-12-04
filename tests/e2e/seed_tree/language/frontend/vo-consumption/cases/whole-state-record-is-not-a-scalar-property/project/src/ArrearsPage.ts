type Summary = { payable: number };

/** @N entryState */
const arrears = { status: { ready: false }, summary: { payable: 0 } };

/** @N componentProp PayableCard#balance.amount */
export function amount(): Summary {
  return arrears.summary;
}
