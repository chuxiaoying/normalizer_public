type Tab = "list" | "settings";
/** @N entryState */
const state: {tab: Tab; saved: Tab} = {tab: "list", saved: "settings"};
export function openSettings(): void {
    state.tab = state.saved;
}
