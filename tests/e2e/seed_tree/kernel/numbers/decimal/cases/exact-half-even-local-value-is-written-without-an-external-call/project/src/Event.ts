import * as N from "@normalizer/stdlib";
/** @N entryState */
const state = { total: 0 };

export async function onLoad(): Promise<void> {
    let total: number;
    /* @normalizer-ir total = N.round(1.125, 2, N.HALF_EVEN) */
    state.total = total;
}
