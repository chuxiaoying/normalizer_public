/** @N entryState */
const first = {saving: false};
/** @N entryState */
const second = {saving: false};
/** @N componentProp Button#second-save.disabled */
export function saveDisabled(): boolean {
    return second.saving;
}
