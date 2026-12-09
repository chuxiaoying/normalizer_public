/** @N entryState */
const state: {x?: number; total: number} = {total: 0};

export function onLoad(): void {
    state.total = state.x ?? 7;
}
