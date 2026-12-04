/** @N entryState */
const state = { expanded: false };
function open(): void {
    state.expanded = true;
}
export function toggleDetails(): void {
    open();
}
