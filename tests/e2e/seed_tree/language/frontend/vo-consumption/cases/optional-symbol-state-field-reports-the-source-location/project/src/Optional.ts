/** @N entryState */
const draft: { units: number; internal?: symbol } = { units: 0 };
/** @N componentProp OrderCard#summary.units */
export function cardUnits(): number {
    return draft.units;
}
