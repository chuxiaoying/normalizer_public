/** @N entryState */
const state = { error: "", notice: "" }

/** @N componentProp Panel#message.textContent */
export function read(): string {
  return state.error || state.notice
}
