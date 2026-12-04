/** @N entryState */
const state = { expanded: false }

export function toggleDetails(): void {
  state.expanded = !state.expanded
}
