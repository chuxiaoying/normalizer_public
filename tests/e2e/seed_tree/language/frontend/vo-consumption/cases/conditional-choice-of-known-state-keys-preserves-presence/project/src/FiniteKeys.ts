/** @N entryState */
const draft: { units?: number; ready: boolean } = { ready: false };
/** @N componentProp OrderCard#summary.present */
export function present(): boolean {
    return (draft.ready ? "units" : "ready") in draft;
}
