/** @N entryState */
const view = { total: 0, fallback: 5 };
/** @N componentProp Card#one.total */
export function read(): number {
    return view.total ?? view.fallback;
}
