/** @N entryState */
const draft: { [key: string]: number; units: number } = { units: 0 };
/** @N componentProp OrderCard#summary.units */
export function cardUnits(): number {
    return draft.units;
}
