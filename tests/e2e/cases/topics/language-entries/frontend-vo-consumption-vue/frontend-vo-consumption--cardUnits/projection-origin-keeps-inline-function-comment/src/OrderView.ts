import * as N from "@normalizer/stdlib";

/** @N entryState */
const draft = { units: 0, ready: false };

export function onUnitsChanged(units: number): void {
    draft.units = units;
    draft.ready = true;
}

/** @N componentProp OrderCard#summary.units */
export function /* expose the current instance for rendering */ cardUnits(): number {
    return draft.ready ? draft.units : 0;
}
