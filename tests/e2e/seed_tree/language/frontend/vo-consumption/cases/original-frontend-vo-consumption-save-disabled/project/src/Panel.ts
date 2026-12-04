/** @N entryState */
const state = { saving: false, loading: false }

/** @N componentProp Button#save.disabled */
export function saveDisabled(): boolean {
  return state.saving || state.loading
}
