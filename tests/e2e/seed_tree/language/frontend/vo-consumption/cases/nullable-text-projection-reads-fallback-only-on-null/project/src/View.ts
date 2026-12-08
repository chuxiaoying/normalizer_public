/** @N entryState */
const view: { label: string | null; fallback: string } = { label: null, fallback: "" };
/** @N componentProp Card#one.label */
export function read(): string {
    return view.label ?? view.fallback;
}
