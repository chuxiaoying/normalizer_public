/** @N entryState */
const state: { x?: number } = {};

/** @N componentProp Display#primary.value */
export function value(): number {
    return state.x ?? 7;
}
