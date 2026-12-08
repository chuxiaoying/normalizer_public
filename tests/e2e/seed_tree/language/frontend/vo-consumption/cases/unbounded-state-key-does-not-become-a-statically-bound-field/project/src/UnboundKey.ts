/** @N entryState */
const draft = { units: 0, fieldName: "units" };
/** @N componentProp OrderCard#summary.present */
export function present(): boolean {
    return draft.fieldName in draft;
}
