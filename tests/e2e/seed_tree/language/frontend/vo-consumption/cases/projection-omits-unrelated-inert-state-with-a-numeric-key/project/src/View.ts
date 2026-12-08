/** @N entryState */
const unrelated = { 7: "daily" };
/** @N entryState */
const view = { total: 0 };

/** @N componentProp Card#one.total */
export function read(): number {
    return view.total;
}
