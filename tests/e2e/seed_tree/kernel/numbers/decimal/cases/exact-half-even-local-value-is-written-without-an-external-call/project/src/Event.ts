/** @N entryState */
const state = { total: 0 };

export async function onLoad(): Promise<void> {
    let total: number;
    /* @normalizer-ir total = round(1.125, 2, HALF_EVEN) */
    state.total = total;
}
