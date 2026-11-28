/** @N entryState */
const state: {notice: string | null} = { notice: null };
export function replaceNotice(): void {
    state.notice ??= "fallback";
}
