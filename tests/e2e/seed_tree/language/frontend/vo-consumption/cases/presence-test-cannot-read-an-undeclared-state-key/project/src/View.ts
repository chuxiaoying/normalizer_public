/** @N entryState */
const view: { total: number } = { total: 0 };

/** @N componentProp Card#one.visible */
export function read(): boolean {
    return "note" in view;
}
