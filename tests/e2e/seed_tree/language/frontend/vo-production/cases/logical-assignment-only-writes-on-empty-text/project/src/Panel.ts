/** @N entryState */
const state = { notice: "" };
export function replaceNotice(): void {
    state.notice ||= "fallback";
}
