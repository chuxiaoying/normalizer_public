interface Input { amount?: number }
/** @N entryState */
const state = {present: false, total: 0};
export function onLoad(input: Input): void {
    const alias = input;
    alias.amount = undefined;
    state.present = "amount" in input;
    state.total = input.amount ?? 7;
}
