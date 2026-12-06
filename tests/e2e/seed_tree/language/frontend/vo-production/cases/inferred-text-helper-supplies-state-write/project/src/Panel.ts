/** @N entryState */
const state = { page: "" }

function selectedPage() {
  return "contacts"
}

export function select(): void {
  state.page = selectedPage()
}
