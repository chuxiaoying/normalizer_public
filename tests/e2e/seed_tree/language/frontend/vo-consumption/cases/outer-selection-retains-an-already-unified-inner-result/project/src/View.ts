/** @N entryState */
const view = { ready: false, delayed: false };

/** @N componentProp Card#one.caption */
export function read(): number | string {
    return view.ready ? (view.delayed ? "delayed" : 9) : 0;
}
