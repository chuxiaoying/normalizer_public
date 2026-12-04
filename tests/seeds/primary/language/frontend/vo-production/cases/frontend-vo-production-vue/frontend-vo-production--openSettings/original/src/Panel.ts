type Tab = "list" | "settings"

/** @N entryState */
const state: { tab: Tab; filter: string } = { tab: "list", filter: "" }

function switchTab(next: Tab): void {
  state.tab = next
  state.filter = ""
}

export function openSettings(): void {
  switchTab("settings")
}
