/** @N entryState */
const state = {count: 0};
export function onLoad(base: number, values: number[]): void {
    state.count = base + values.length;
}
