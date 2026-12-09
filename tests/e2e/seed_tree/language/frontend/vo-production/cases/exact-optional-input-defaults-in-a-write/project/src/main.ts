/** @N entryState */
const state: {x?: number; total: number} = {total: 0};

export function onLoad(input: { x?: number } & { ok: boolean }): void {
    state.total = input.x ?? 7;
}
