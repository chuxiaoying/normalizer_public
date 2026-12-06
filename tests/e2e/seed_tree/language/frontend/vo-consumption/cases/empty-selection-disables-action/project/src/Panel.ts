/** @N entryState */
const state = { busy: false, selection: "" }

/** @N componentProp Panel#message.disabled */
export function read(): boolean {
  return state.busy || !state.selection
}
